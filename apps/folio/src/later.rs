//! Writes that a page turn shouldn't wait for (DoD Q2). Each one is forced to the disk, which
//! takes a phone tens of milliseconds, so they happen on a thread of their own, in order.

use std::sync::mpsc::{Sender, channel};

use folio_library::Library;

type Job = Box<dyn FnOnce(&Library) + Send>;

/// A library whose writes can be left for later. Reading it waits for them, so what is read is
/// always what was last written.
#[derive(Debug)]
pub struct Later {
    library: Library,
    /// None when the phone wouldn't start a thread: writes then happen at once.
    jobs: Option<Sender<Job>>,
}

impl Later {
    pub fn new(library: Library) -> Self {
        let (jobs, waiting) = channel::<Job>();
        let mine = library.clone();
        let started = std::thread::Builder::new()
            .name("folio-save".to_owned())
            .spawn(move || waiting.into_iter().for_each(|job| job(&mine)));
        Self {
            library,
            jobs: started.is_ok().then_some(jobs),
        }
    }

    /// Writes something soon, after everything asked for before it.
    pub fn write(&self, job: impl FnOnce(&Library) + Send + 'static) {
        let job: Job = Box::new(job);
        let left = match &self.jobs {
            Some(jobs) => jobs.send(job).err().map(|unsent| unsent.0),
            None => Some(job),
        };
        if let Some(job) = left {
            job(&self.library);
        }
    }

    /// The library, once every write asked for has been made.
    pub fn library(&self) -> &Library {
        let (done, written) = channel();
        self.write(move |_| {
            done.send(()).ok();
        });
        // An error means the thread is gone, and its writes with it: nothing left to wait for.
        written.recv().ok();
        &self.library
    }
}

impl Drop for Later {
    fn drop(&mut self) {
        self.library();
    }
}

#[cfg(test)]
mod tests {
    use super::Later;
    use folio_library::{Library, SavedSpot};
    use std::time::Duration;

    // DoD N4, Q2: a turn doesn't wait for the disk, and nothing it saved is lost or out of order.
    #[test]
    fn what_is_read_is_what_was_last_written() {
        let dir = std::env::temp_dir().join(format!("folio-later-{}", std::process::id()));
        let library = Library::new(&dir);
        let spot = |byte| SavedSpot {
            chapter: 1,
            block: 2,
            byte,
        };
        let later = Later::new(library.clone());
        later.write(|_| std::thread::sleep(Duration::from_millis(20)));
        for byte in 0..20 {
            later.write(move |l| l.save_spot("a", spot(byte)).unwrap());
        }
        assert_eq!(library.spot("a"), None, "a write held up its caller");
        assert_eq!(later.library().spot("a"), Some(spot(19)));
        later.write(move |l| l.save_spot("a", spot(20)).unwrap());
        drop(later);
        assert_eq!(library.spot("a"), Some(spot(20)), "closing lost a write");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
