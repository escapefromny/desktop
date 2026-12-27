// The slice of Node's test API the unit tests use. Declared here instead of
// depending on @types/node, whose globals would collide with GJS's.

declare module 'node:test' {
    interface TestContext {
        skip(message?: string): void;
    }
    type Body = (t: TestContext) => void | Promise<void>;
    export function describe(name: string, body: () => void): void;
    export function test(name: string, body: Body): void;
}

declare module 'node:assert/strict' {
    function ok(value: unknown, message?: string): asserts value;
    namespace ok {
        function ok(value: unknown, message?: string): asserts value;
        function equal(actual: unknown, expected: unknown, message?: string): void;
        function notEqual(actual: unknown, expected: unknown, message?: string): void;
        function deepEqual(actual: unknown, expected: unknown, message?: string): void;
        function throws(block: () => unknown, error?: RegExp | (new (...args: never[]) => Error), message?: string): void;
        function doesNotThrow(block: () => unknown, message?: string): void;
        function match(value: string, pattern: RegExp, message?: string): void;
        function doesNotMatch(value: string, pattern: RegExp, message?: string): void;
    }
    export default ok;
}

declare module 'node:fs' {
    /** Paths are relative to the working directory: the tests run from the repo root. */
    export function readFileSync(path: string, encoding: 'utf8'): string;
    export function existsSync(path: string): boolean;
    export function readdirSync(path: string): string[];
}
