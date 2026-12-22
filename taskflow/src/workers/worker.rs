
use sqlx::SqlitePool;
use anyhow::Result;
use tokio::time::{sleep, Duration};
use chrono::Utc;

use crate::jobs::model::Job;

async fn claim_job(pool: &SqlitePool) -> Result<Option<Job>> {
    let now = Utc::now().timestamp();

    // Each UPDATE claims one queued job atomically.
    // SQLite serializes competing write transactions.
    let job = sqlx::query_as::<_, Job>(
        r#"
        UPDATE jobs
        SET status = 'running',
            attempts = attempts + 1
        WHERE id = (
            SELECT id
            FROM jobs
            WHERE status = 'queued'
              AND run_at <= ?
            ORDER BY created_at ASC
            LIMIT 1
        )
        AND status = 'queued'
        RETURNING *
        "#
    )
    .bind(now)
    .fetch_optional(pool)
    .await?;

    Ok(job)
}

async fn execute_job(job: &Job) -> Result<()> {
    println!(
        "[Worker] Processing job: {} | Type: {} | Attempt: {}",
        job.id,
        job.job_type,
        job.attempts
    );

    // Simulate actual background processing.
    match job.job_type.as_str() {

        "email" => {
            println!("Sending email: {}", job.payload);

            sleep(Duration::from_secs(3)).await;
        }

        "report" => {
            println!("Generating report: {}", job.payload);

            sleep(Duration::from_secs(5)).await;
        }

        "fail" => {
            println!("Simulating a failed job...");

            sleep(Duration::from_secs(2)).await;

            anyhow::bail!("Simulated job failure");
        }

        _ => {
            anyhow::bail!("Unsupported job type");
        }
    }

    println!("[Worker] Job {} completed.", job.id);

    Ok(())
}

async fn update_job_success(
    pool: &SqlitePool,
    job_id: &str,
) -> Result<()> {
    sqlx::query(
        "UPDATE jobs SET status = 'completed' WHERE id = ? AND status = 'running'"
    )
    .bind(job_id)
    .execute(pool)
    .await?;

    Ok(())
}

async fn update_job_failure(
    pool: &SqlitePool,
    job: &Job,
) -> Result<()> {

    let now = Utc::now().timestamp();

    if job.attempts >= job.max_attempts {

        sqlx::query(
            "UPDATE jobs SET status = 'dead' WHERE id = ? AND status = 'running'"
        )
        .bind(&job.id)
        .execute(pool)
        .await?;

        println!("[Worker] Job {} permanently failed.", job.id);

    } else {

        // Exponential backoff: 2, 4, 8, 16... seconds.
        let delay = 2_i64.pow(job.attempts.min(6) as u32);

        sqlx::query(
            r#"
            UPDATE jobs
            SET status = 'queued',
                run_at = ?
            WHERE id = ? AND status = 'running'
            "#
        )
        .bind(now + delay)
        .bind(&job.id)
        .execute(pool)
        .await?;

        println!(
            "[Worker] Job {} failed. Retry scheduled in {} seconds.",
            job.id,
            delay
        );
    }

    Ok(())
}

async fn worker_loop(
    worker_id: usize,
    pool: SqlitePool,
) {
    println!("[Worker {}] Started.", worker_id);

    loop {
        match claim_job(&pool).await {

            Ok(Some(job)) => {

                println!(
                    "[Worker {}] Claimed job {}",
                    worker_id,
                    job.id
                );

                match execute_job(&job).await {

                    Ok(_) => {
                        if let Err(error) =
                            update_job_success(&pool, &job.id).await
                        {
                            eprintln!(
                                "[Worker {}] Failed to update job: {}",
                                worker_id,
                                error
                            );
                        }
                    }

                    Err(error) => {
                        eprintln!(
                            "[Worker {}] Job error: {}",
                            worker_id,
                            error
                        );

                        if let Err(update_error) =
                            update_job_failure(&pool, &job).await
                        {
                            eprintln!(
                                "[Worker {}] Failed to schedule retry: {}",
                                worker_id,
                                update_error
                            );
                        }
                    }
                }
            }

            Ok(None) => {
                // No available jobs.
                sleep(Duration::from_secs(1)).await;
            }

            Err(error) => {
                eprintln!(
                    "[Worker {}] Queue error: {}",
                    worker_id,
                    error
                );

                sleep(Duration::from_secs(2)).await;
            }
        }
    }
}

pub fn start_workers(
    pool: SqlitePool,
    worker_count: usize,
) {
    for worker_id in 1..=worker_count {

        let worker_pool = pool.clone();

        tokio::spawn(async move {
            worker_loop(worker_id, worker_pool).await;
        });
    }

    println!("Started {} background workers.", worker_count);
}
