//! Skipping what is out of date by the time its turn comes.
use async_channel::Receiver;

/// `first`, or while that is `passing` and more is waiting, what comes after
/// it. Nothing else is taken from `queue`.
pub fn latest<T>(first: T, queue: &Receiver<T>, passing: impl Fn(&T) -> bool) -> T {
    let mut now = first;
    // Looked at before the next is taken, or that one would be lost.
    while passing(&now) {
        let Ok(next) = queue.try_recv() else { break };
        now = next;
    }
    now
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is handled of `all`, where even numbers are passing.
    fn handled(all: &[u32]) -> Vec<u32> {
        let (tell, queue) = async_channel::unbounded();
        all.iter().for_each(|n| tell.try_send(*n).unwrap());
        let mut out = vec![];
        while let Ok(first) = queue.try_recv() {
            out.push(latest(first, &queue, |n| n % 2 == 0));
        }
        out
    }

    #[test]
    fn only_what_is_passing_is_skipped() {
        assert_eq!(handled(&[2, 4, 6]), [6]);
        assert_eq!(handled(&[2, 4, 1, 3, 5]), [1, 3, 5], "none of the others is lost");
        assert_eq!(handled(&[1, 2, 3, 4]), [1, 3, 4]);
        assert!(handled(&[]).is_empty());
    }
}
