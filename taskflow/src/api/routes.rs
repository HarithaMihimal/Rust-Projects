
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json,
    Router,
};

use sqlx::SqlitePool;
use uuid::Uuid;
use chrono::Utc;

use crate::jobs::model::{
    CreateJobRequest,
    CreateJobResponse,
    Job,
};

pub fn create_routes(pool: SqlitePool) -> Router {
    Router::new()
        .route("/jobs", post(create_job))
        .route("/jobs", get(get_all_jobs))
        .route("/jobs/{id}", get(get_job))
        .with_state(pool)
}

async fn create_job(
    State(pool): State<SqlitePool>,
    Json(request): Json<CreateJobRequest>,
) -> Result<(StatusCode, Json<CreateJobResponse>), (StatusCode, String)> {

    if request.job_type.trim().is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "Job type cannot be empty".to_string(),
        ));
    }

    let max_attempts = request.max_attempts.unwrap_or(3);

    if !(1..=10).contains(&max_attempts) {
        return Err((
            StatusCode::BAD_REQUEST,
            "max_attempts must be between 1 and 10".to_string(),
        ));
    }

    let job_id = Uuid::new_v4().to_string();

    let payload = serde_json::to_string(&request.payload)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let now = Utc::now().timestamp();

    sqlx::query(
        r#"
        INSERT INTO jobs (
            id,
            job_type,
            payload,
            status,
            attempts,
            max_attempts,
            created_at,
            run_at
        )
        VALUES (?, ?, ?, 'queued', 0, ?, ?, ?)
        "#
    )
    .bind(&job_id)
    .bind(&request.job_type)
    .bind(&payload)
    .bind(max_attempts)
    .bind(now)
    .bind(now)
    .execute(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok((
        StatusCode::CREATED,
        Json(CreateJobResponse {
            message: "Job submitted successfully".to_string(),
            job_id,
        }),
    ))
}

async fn get_all_jobs(
    State(pool): State<SqlitePool>,
) -> Result<Json<Vec<Job>>, (StatusCode, String)> {

    let jobs = sqlx::query_as::<_, Job>(
        "SELECT * FROM jobs ORDER BY created_at DESC"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(jobs))
}

async fn get_job(
    State(pool): State<SqlitePool>,
    Path(id): Path<String>,
) -> Result<Json<Job>, (StatusCode, String)> {

    let job = sqlx::query_as::<_, Job>(
        "SELECT * FROM jobs WHERE id = ?"
    )
    .bind(&id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    match job {
        Some(job) => Ok(Json(job)),
        None => Err((
            StatusCode::NOT_FOUND,
            "Job not found".to_string(),
        )),
    }
}
