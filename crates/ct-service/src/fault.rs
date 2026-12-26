//! The boundary around every request (ADR-0118): a fault in the program (a panic) ends the
//! request it happened in with a plain message, and the program goes on. Without it the desktop
//! page waited for an answer that never came, and `serve` dropped the connection.

use std::any::Any;
use std::future::{Future, poll_fn};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::task::Poll;

use crate::error::ServiceError;

/// What the person reads. The place in the program is in the log ([`log_faults`]).
const MESSAGE: &str = "OpenChainTrail hit a fault of its own and stopped this request. The rest of the program goes on. Please try again. If it happens every time, report it as a problem.";

fn fault(_: Box<dyn Any + Send>) -> ServiceError {
    ServiceError::internal(MESSAGE)
}

/// `work`'s result, or an error where it panics.
///
/// What a panic leaves half done is safe to go on with: a request's own state goes with it, the
/// service's shared state is behind locks taken whatever became of their last holder, and files
/// are written beside the old one and put in its place.
pub async fn caught<T>(
    work: impl Future<Output = Result<T, ServiceError>>,
) -> Result<T, ServiceError> {
    let mut work = pin!(work);
    poll_fn(|cx| {
        catch_unwind(AssertUnwindSafe(|| work.as_mut().poll(cx)))
            .unwrap_or_else(|p| Poll::Ready(Err(fault(p))))
    })
    .await
}

/// [`caught`], of work that does not wait.
pub fn caught_now<T>(work: impl FnOnce() -> Result<T, ServiceError>) -> Result<T, ServiceError> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|p| Err(fault(p)))
}

/// Writes every fault to the log: where in the program it happened, never what it said, which
/// may hold an address or a file's content. Call once at start, after the log.
pub fn log_faults() {
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map_or_else(
            || "an unknown place".to_string(),
            |l| format!("{}:{}", l.file(), l.line()),
        );
        tracing::error!("a fault in the program at {place}");
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;

    fn broken(broken: bool) -> u32 {
        assert!(!broken, "holds TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t");
        7
    }

    #[tokio::test]
    async fn a_fault_ends_its_request_with_a_plain_message() {
        // Before and after a wait, as a trace panics between two requests.
        for waits in [false, true] {
            let r = caught(async {
                if waits {
                    tokio::task::yield_now().await;
                }
                Ok(broken(true))
            })
            .await;
            let e = r.unwrap_err();
            assert_eq!(e.kind, ErrorKind::Internal);
            assert!(e.message.contains("try again") && !e.message.contains("TR7"));
        }
        assert_eq!(caught(async { Ok(broken(false)) }).await.unwrap(), 7);
        assert!(caught_now(|| Ok(broken(true))).is_err());
        assert_eq!(caught_now(|| Ok(broken(false))).unwrap(), 7);
        let own = caught_now::<u32>(|| Err(ServiceError::invalid("typed wrong")));
        assert_eq!(own.unwrap_err().message, "typed wrong");
    }
}
