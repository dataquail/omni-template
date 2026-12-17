use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use pretty_assertions::assert_eq;
use tokio::sync::watch;

use crate::scheduler::every;

#[tokio::test(start_paused = true)]
async fn runs_once_per_period_starting_one_period_from_now_and_stops_on_shutdown() {
    let (stop, shutdown) = watch::channel(false);
    let runs = Rc::new(Cell::new(0));
    let counted = Rc::clone(&runs);
    let schedule = every(Duration::from_secs(60), shutdown, move || {
        counted.set(counted.get() + 1);
        async {}
    });
    let observed = async {
        tokio::time::sleep(Duration::from_secs(59)).await;
        let before_first = runs.get();
        tokio::time::sleep(Duration::from_secs(2 * 60 + 2)).await;
        let after_three = runs.get();
        stop.send(true).unwrap();
        (before_first, after_three)
    };

    let ((), counts) = tokio::join!(schedule, observed);

    assert_eq!(counts, (0, 3));
}
