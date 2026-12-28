use toxi::prelude::*;
use toxi_queue::Queue;
use std::sync::Arc;

pub async fn init_queue() -> Result<Arc<Queue>> {
    println!("Initializing queue...");

    let queue = Queue::memory();

    println!("Queue initialized.");
    Ok(Arc::new(queue))
}

async fn enqueue(_req: Request) -> Result<Response> {
    Ok(Response::json(serde_json::json!({ "status": "job_enqueued" })))
}

pub fn queue_routes(router: &mut Router) {
    router.post("/queue/job", enqueue);
}
