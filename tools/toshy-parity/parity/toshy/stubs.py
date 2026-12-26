"""Stand-ins for the modules a reference config imports.

Nothing the config imports from outside the standard library is executed.
Each such module is replaced by a stand-in built from its source text
without running it: literal constants keep their values, classes become
inert classes whose instances start with the literal defaults their
constructor assigns, and everything else is an inert object. A few pure
model modules of the keymapper, which only define key and modifier tables,
are loaded for real (`real`), with bytecode writing off so that nothing is
written into the reference tree.
"""

import ast
import importlib.abc
import importlib.machinery
import importlib.util
import operator
import os
import sys
import types

# Values the inert environment object answers `get(key, default)` with
# (desktop, distro and desktop version for the context being loaded).
ENV_OVERRIDES = {}


class Inert:
    """Accepts anything and does nothing: falsy, empty, equal only to itself."""

    def __init__(self, *args, **kwargs):
        pass

    def __getattr__(self, name):
        if name.startswith("__") and name.endswith("__"):
            raise AttributeError(name)
        return Inert()

    def __call__(self, *args, **kwargs):
        return Inert()

    def get(self, key, default=None):
        return ENV_OVERRIDES.get(key, default)

    def __getitem__(self, key):
        return ENV_OVERRIDES.get(key, Inert())

    def __setitem__(self, key, value):
        pass

    def __bool__(self):
        return False

    def __iter__(self):
        return iter(())

    def __len__(self):
        return 0

    def __contains__(self, item):
        return False

    def __str__(self):
        return ""

    def __format__(self, spec):
        return ""

    def __int__(self):
        return 0

    __index__ = __int__

    def __float__(self):
        return 0.0

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False

    def __eq__(self, other):
        return self is other

    def __hash__(self):
        return id(self)

    def __lt__(self, other):
        return False

    __le__ = __gt__ = __ge__ = __lt__

    def _same(self, *args):
        return self

    __and__ = __or__ = __xor__ = __add__ = __sub__ = __mul__ = _same
    __rand__ = __ror__ = __rxor__ = __radd__ = __rsub__ = __rmul__ = _same
    __truediv__ = __floordiv__ = __mod__ = __neg__ = __invert__ = _same


_BINOPS = {
    ast.Add: operator.add, ast.Sub: operator.sub, ast.Mult: operator.mul,
    ast.LShift: operator.lshift, ast.RShift: operator.rshift,
    ast.BitOr: operator.or_, ast.BitAnd: operator.and_, ast.BitXor: operator.xor,
}


def _literal(node, names):
    """The value of a literal expression (constants, containers of them,
    integer arithmetic and bit operations), resolving bare names through
    `names`; raises ValueError when it is not one."""
    if isinstance(node, ast.Name):
        if node.id in names:
            return names[node.id]
        raise ValueError(node.id)
    if isinstance(node, ast.BinOp) and type(node.op) in _BINOPS:
        left, right = _literal(node.left, names), _literal(node.right, names)
        if not all(isinstance(v, int) for v in (left, right)):
            raise ValueError("arithmetic on non-integers")
        return _BINOPS[type(node.op)](left, right)
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.USub, ast.Invert)):
        value = _literal(node.operand, names)
        if not isinstance(value, int):
            raise ValueError("arithmetic on a non-integer")
        return -value if isinstance(node.op, ast.USub) else ~value
    return ast.literal_eval(node)


class SourceModel:
    """What a module's source says without running it."""

    def __init__(self, tree, resolve_import):
        self.constants = {}
        self.classes = {}
        self.functions = set()
        for node in tree.body:
            if isinstance(node, ast.ImportFrom) and node.level == 0 and node.module:
                imported = resolve_import(node.module)
                for a in node.names:
                    if imported is not None and a.name in imported.constants:
                        self.constants[a.asname or a.name] = imported.constants[a.name]
            elif isinstance(node, ast.Assign) and len(node.targets) == 1 \
                    and isinstance(node.targets[0], ast.Name):
                try:
                    self.constants[node.targets[0].id] = _literal(node.value, self.constants)
                except (ValueError, TypeError, SyntaxError):
                    pass
            elif isinstance(node, ast.ClassDef):
                self.classes[node.name] = node
            elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                self.functions.add(node.name)

    def make_class(self, name):
        node = self.classes[name]
        class_attrs, defaults = {}, {}
        for item in node.body:
            if isinstance(item, ast.Assign) and len(item.targets) == 1 \
                    and isinstance(item.targets[0], ast.Name):
                try:
                    class_attrs[item.targets[0].id] = _literal(
                        item.value, {**self.constants, **class_attrs})
                except (ValueError, TypeError, SyntaxError):
                    pass
            elif isinstance(item, ast.FunctionDef) and item.name == "__init__":
                for stmt in ast.walk(item):
                    if isinstance(stmt, ast.Assign) and len(stmt.targets) == 1:
                        t = stmt.targets[0]
                        if isinstance(t, ast.Attribute) and isinstance(t.value, ast.Name) \
                                and t.value.id == "self" and not t.attr.startswith("_"):
                            try:
                                defaults.setdefault(t.attr, _literal(stmt.value, self.constants))
                            except (ValueError, TypeError, SyntaxError):
                                pass

        def __init__(self, *args, **kwargs):
            for k, v in type(self).DEFAULTS.items():
                setattr(self, k, v)
            for k, v in type(self).OVERRIDES.items():
                setattr(self, k, v)
            INSTANCES.append(self)

        attrs = dict(class_attrs, __init__=__init__, DEFAULTS=defaults, OVERRIDES={})
        return type(name, (Inert,), attrs)


# Every instance of a class made by SourceModel, in creation order.
INSTANCES = []


def _inert_function(name):
    def f(*args, **kwargs):
        return Inert()
    f.__name__ = name
    return f


class StandIn(types.ModuleType):
    def __init__(self, name, model):
        super().__init__(name)
        self.__path__ = []          # every stand-in can hold submodules
        self._model = model
        if model is not None:
            for k, v in model.constants.items():
                setattr(self, k, v)
            for k in model.classes:
                setattr(self, k, model.make_class(k))
            for k in model.functions:
                if not hasattr(self, k):
                    setattr(self, k, _inert_function(k))

    def __getattr__(self, name):
        if name.startswith("__") and name.endswith("__"):
            raise AttributeError(name)
        value = Inert()
        setattr(self, name, value)
        return value


class Finder(importlib.abc.MetaPathFinder, importlib.abc.Loader):
    """Serves every import outside the standard library.

    `real` names modules loaded from their source under `root`; `provided`
    maps module names to ready module objects (the config API stand-in);
    every other module becomes a StandIn built from its source under
    `root` when that exists."""

    def __init__(self, root, real=(), provided=None):
        self.root = root
        self.real = set(real)
        self.provided = dict(provided or {})
        self._models = {}

    def _source_path(self, fullname):
        base = os.path.join(self.root, *fullname.split("."))
        for path in (base + ".py", os.path.join(base, "__init__.py")):
            if os.path.isfile(path):
                return path
        return None

    def model(self, fullname):
        if fullname in self._models:
            return self._models[fullname]
        self._models[fullname] = None       # guards against import cycles
        path = self._source_path(fullname)
        if path is None:
            return None
        with open(path, encoding="utf-8") as f:
            tree = ast.parse(f.read(), path)
        model = SourceModel(tree, self.model)
        self._models[fullname] = model
        return model

    def find_spec(self, fullname, path=None, target=None):
        top = fullname.split(".")[0]
        if top in sys.stdlib_module_names or top == "parity":
            return None
        if fullname in self.real:
            source = self._source_path(fullname)
            if source is None:
                raise ImportError(f"{fullname} is not under {self.root}")
            return importlib.util.spec_from_file_location(fullname, source)
        return importlib.machinery.ModuleSpec(fullname, self, is_package=True)

    def create_module(self, spec):
        if spec.name in self.provided:
            return self.provided[spec.name]
        return StandIn(spec.name, self.model(spec.name))

    def exec_module(self, module):
        pass


def install(finder):
    sys.dont_write_bytecode = True
    sys.meta_path.insert(0, finder)
