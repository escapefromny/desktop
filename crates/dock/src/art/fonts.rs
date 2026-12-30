//! The fonts labels are measured and drawn in: the system's, with the faces
//! labels use held in memory, at most [`MAX_HELD`] in all. A face left as a
//! file is opened and mapped again every time a label is measured, and a
//! big page measures thousands: the label family is held from the start,
//! and a fallback face (CJK, emoji) once a label has needed it.
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use resvg::usvg::fontdb::{Database, FaceInfo, Family, ID, Source};
use resvg::usvg::{self, FallbackSelectionFn, FontResolver};

/// The most font data held in memory.
pub(crate) const MAX_HELD: usize = 64 * 1024 * 1024;
/// Fallback choices remembered (by character and the faces a label already
/// uses); past that they are forgotten, and found again as they are needed.
pub(crate) const CHOSEN: usize = 4096;

static DESKTOP: AtomicBool = AtomicBool::new(false);

/// Draws text in the desktop's interface font (as the shell does) rather
/// than fontconfig's sans-serif. Asked once, when the fonts are first looked
/// up (at the start, by [`super::warm`]).
pub fn follow_desktop_font() {
    DESKTOP.store(true, Ordering::Relaxed);
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What `cmd` prints, or nothing if it fails or takes more than a second.
fn output(cmd: &str, args: &[&str]) -> Option<String> {
    let mut child = std::process::Command::new(cmd)
        .args(args)
        .env_remove(efnyui::thrift::POOLS)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + Duration::from_secs(1);
    while child.try_wait().ok()?.is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// The family fontconfig gives `name`.
fn fc_family(name: &str) -> Option<String> {
    output("fc-match", &["-f", "%{family[0]}", name])
}

/// Whether the desktop has its animations on. It is if it does not say.
pub fn animates() -> bool {
    let set = output(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "enable-animations"],
    );
    set.as_deref() != Some("false")
}

/// The interface font's name (`Ubuntu Sans 11` gives `Ubuntu Sans`).
fn desktop_font() -> Option<String> {
    let set = output(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "font-name"],
    )?;
    let name = set
        .trim_matches('\'')
        .trim_end_matches(|c: char| c.is_ascii_digit() || " .".contains(c));
    Some(name.to_string())
}

/// The files `family`'s faces are read from.
pub(crate) fn files_of(db: &Database, family: &str) -> Vec<PathBuf> {
    let named = |f: &FaceInfo| f.families.iter().any(|(n, _)| n == family);
    let file = |f: &FaceInfo| match &f.source {
        Source::File(path) => Some(path.clone()),
        _ => None,
    };
    db.faces().filter(|f| named(f)).filter_map(file).collect()
}

/// Reads each of `files` into memory, while they fit in `max` bytes in all,
/// and has `db` use its faces from there; the bytes held. A file that does
/// not fit, cannot be read, or has no faces in `db` (any more) is left.
/// Every face keeps its place in `db`'s order (see [`in_order`]).
pub(crate) fn hold(db: &mut Database, files: &[PathBuf], max: usize) -> usize {
    let mut held = 0;
    let mut read: HashMap<PathBuf, Vec<FaceInfo>> = HashMap::new();
    for path in files {
        let named = db
            .faces()
            .any(|f| matches!(&f.source, Source::File(p) if p == path));
        // Looked at first, so that a file bigger than the room is not read.
        let size = std::fs::metadata(path).map_or(u64::MAX, |m| m.len());
        if !named || read.contains_key(path) || size > (max - held) as u64 {
            continue;
        }
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        if bytes.len() > max - held {
            continue;
        }
        held += bytes.len();
        let mut one = Database::new();
        one.load_font_source(Source::Binary(Arc::new(bytes)));
        read.insert(path.clone(), one.faces().cloned().collect());
    }
    if !read.is_empty() {
        *db = in_order(db, &read);
    }
    held
}

/// `db` made again with each file of `read` replaced by the faces read
/// from it, where the file's first face was. usvg's fallback takes the
/// first face in this order that has a glyph, so a face out of place
/// changes what a label draws in. Removing a file's faces and loading them
/// again would put them in whatever slots fontdb hands back (the last freed
/// first, so a collection comes back reversed); a database built in order
/// from nothing keeps the order as it is built.
fn in_order(db: &Database, read: &HashMap<PathBuf, Vec<FaceInfo>>) -> Database {
    let mut out = Database::new();
    out.set_serif_family(db.family_name(&Family::Serif));
    out.set_sans_serif_family(db.family_name(&Family::SansSerif));
    out.set_cursive_family(db.family_name(&Family::Cursive));
    out.set_fantasy_family(db.family_name(&Family::Fantasy));
    out.set_monospace_family(db.family_name(&Family::Monospace));
    let mut placed: HashSet<&PathBuf> = HashSet::new();
    for face in db.faces() {
        let file = match &face.source {
            Source::File(path) => read.get_key_value(path),
            _ => None,
        };
        match file {
            Some((path, faces)) if placed.insert(path) => {
                faces.iter().for_each(|f| {
                    out.push_face_info(f.clone());
                });
            }
            Some(_) => {}
            None => {
                out.push_face_info(face.clone());
            }
        }
    }
    out
}

/// The face chosen for a character, by the character and the faces a label
/// already uses.
type Chosen = HashMap<(char, Vec<ID>), Option<ID>>;

/// `inner`, remembering what it chose, and telling `wanted` of each face it
/// chose from a file.
pub(crate) fn remembering(
    inner: FallbackSelectionFn<'static>,
    wanted: Arc<Mutex<Vec<PathBuf>>>,
) -> FallbackSelectionFn<'static> {
    let chosen: Mutex<Chosen> = Mutex::default();
    Box::new(move |c, used, db| {
        let key = (c, used.to_vec());
        if let Some(&id) = lock(&chosen).get(&key) {
            return id;
        }
        let id = inner(c, used, db);
        if let Some((Source::File(path), _)) = id.and_then(|id| db.face_source(id)) {
            let mut wanted = lock(&wanted);
            if !wanted.contains(&path) {
                wanted.push(path);
            }
        }
        let mut chosen = lock(&chosen);
        if chosen.len() >= CHOSEN {
            chosen.clear();
        }
        chosen.insert(key, id);
        id
    })
}

/// Makes the selector that chooses a face for a character the label
/// family has no glyph for (each options' own: it remembers its choices).
pub(crate) type Fallback = fn() -> FallbackSelectionFn<'static>;

/// The options labels are measured with, and what was held to make them.
pub(crate) struct Fonts {
    pub(crate) options: Arc<usvg::Options<'static>>,
    family: String,
    fallback: Fallback,
    max: usize,
    pub(crate) held: usize,
    /// Fallback files labels have needed since the options were made.
    pub(crate) wanted: Arc<Mutex<Vec<PathBuf>>>,
    /// Fallback files held or found not to fit: not tried again.
    tried: HashSet<PathBuf>,
}

impl Fonts {
    /// Fonts of `db` drawing in `family`, its files held, at most `max`,
    /// with usvg's fallback (the first face in order that has the glyph).
    pub(crate) fn new(db: Database, family: &str, max: usize) -> Fonts {
        Fonts::choosing(db, family, max, FontResolver::default_fallback_selector)
    }

    /// As [`Fonts::new`], with the fallback `fallback` makes.
    pub(crate) fn choosing(
        mut db: Database,
        family: &str,
        max: usize,
        fallback: Fallback,
    ) -> Fonts {
        let files = files_of(&db, family);
        let held = hold(&mut db, &files, max);
        db.set_sans_serif_family(family);
        let wanted = Arc::default();
        Fonts {
            options: Arc::new(made(db, family, fallback, &wanted)),
            family: family.into(),
            fallback,
            max,
            held,
            wanted,
            tried: HashSet::new(),
        }
    }

    /// The system's fonts, in the desktop's or fontconfig's sans-serif.
    fn system() -> Fonts {
        let mut db = Database::new();
        db.load_system_fonts();
        let wanted = DESKTOP
            .load(Ordering::Relaxed)
            .then(desktop_font)
            .flatten()
            .unwrap_or_else(|| "sans-serif".into());
        // Without fontconfig, any font beats none.
        let any = || Some(db.faces().next()?.families.first()?.0.clone());
        let family = fc_family(&wanted).or_else(any).unwrap_or(wanted);
        Fonts::new(db, &family, MAX_HELD)
    }

    /// The options, made again first if a label has needed a fallback face
    /// that is not yet held and fits.
    pub(crate) fn current(&mut self) -> Arc<usvg::Options<'static>> {
        let new: Vec<PathBuf> = std::mem::take(&mut *lock(&self.wanted))
            .into_iter()
            .filter(|p| self.tried.insert(p.clone()))
            .collect();
        if !new.is_empty() {
            let mut db = (*self.options.fontdb).clone();
            let held = hold(&mut db, &new, self.max - self.held);
            if held > 0 {
                self.held += held;
                self.options = Arc::new(made(db, &self.family, self.fallback, &self.wanted));
            }
        }
        self.options.clone()
    }
}

fn made(
    db: Database,
    family: &str,
    fallback: Fallback,
    wanted: &Arc<Mutex<Vec<PathBuf>>>,
) -> usvg::Options<'static> {
    let fallback = fallback();
    usvg::Options {
        font_family: family.into(),
        fontdb: Arc::new(db),
        font_resolver: FontResolver {
            select_font: FontResolver::default_font_selector(),
            select_fallback: remembering(fallback, wanted.clone()),
        },
        ..usvg::Options::default()
    }
}

/// The options labels are measured with now.
pub(crate) fn options() -> Arc<usvg::Options<'static>> {
    static FONTS: OnceLock<Mutex<Fonts>> = OnceLock::new();
    lock(FONTS.get_or_init(|| Mutex::new(Fonts::system()))).current()
}
