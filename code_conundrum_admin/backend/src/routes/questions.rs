use axum::{
    extract::{Path, State},
    routing::{get, post, patch, delete},
    Json, Router,
    middleware
};
use mongodb::bson::{doc, oid::ObjectId, DateTime};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::str::FromStr;

use crate::{
    state::AppState,
    error::AppError,
    models::{
        question::Question,
        answer::Answer,
        round::{Round, RoundStatus}
    },
    middleware::auth::{authenticate, authorize_admin},
    routes::users::GeneralResponse,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionInput {
    pub question: String,
    pub correct_answer: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateQuestionsRequest {
    pub round_id: String,
    pub questions: Vec<QuestionInput>,
}

#[derive(Deserialize)]
pub struct UpdateQuestionRequest {
    pub question: Option<String>,
}

#[derive(Serialize)]
pub struct CreatedQuestionsResponse {
    success: bool,
    message: String,
    data: CreatedData,
}

#[derive(Serialize)]
pub struct CreatedData {
    questions: Vec<Question>,
    answers: Vec<Answer>,
}

#[derive(Serialize)]
pub struct QuestionsListResponse {
    success: bool,
    message: String,
    data: Vec<Question>,
}

#[derive(Serialize)]
pub struct QuestionItemResponse {
    success: bool,
    message: String,
    data: Question,
}

pub async fn create_questions_with_answers(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateQuestionsRequest>,
) -> Result<Json<CreatedQuestionsResponse>, AppError> {
    let round_oid = ObjectId::from_str(&payload.round_id).map_err(|_| AppError::BadRequest("Invalid round ID".into()))?;
    let rounds_collection = state.db.collection::<Round>("rounds");

    let round = rounds_collection.find_one(doc! { "_id": round_oid }).await?
        .ok_or_else(|| AppError::NotFound("Round not found".into()))?;

    if !matches!(round.status, RoundStatus::DRAFT) {
        return Err(AppError::BadRequest("Can only add questions to DRAFT rounds".into()));
    }

    let answers_collection = state.db.collection::<Answer>("answers");
    let questions_collection = state.db.collection::<Question>("questions");

    let mut answers_to_insert = Vec::new();
    for q in &payload.questions {
        answers_to_insert.push(Answer {
            id: Some(ObjectId::new()),
            round_id: round_oid,
            code: q.correct_answer.clone(),
            created_at: Some(DateTime::now()),
            updated_at: Some(DateTime::now()),
        });
    }

    let answer_ids = answers_collection.insert_many(answers_to_insert.clone()).await?;

    let mut questions_to_insert = Vec::new();
    for (i, q) in payload.questions.iter().enumerate() {
        let answer_id_value = answer_ids.inserted_ids.get(&i).unwrap();
        let answer_oid = answer_id_value.as_object_id().unwrap();

        questions_to_insert.push(Question {
            id: Some(ObjectId::new()),
            round_id: round_oid,
            question: q.question.clone(),
            correct_answer_id: answer_oid,
            created_at: Some(DateTime::now()),
            updated_at: Some(DateTime::now()),
        });
    }

    questions_collection.insert_many(questions_to_insert.clone()).await?;

    Ok(Json(CreatedQuestionsResponse {
        success: true,
        message: format!("{} questions successfully created", questions_to_insert.len()),
        data: CreatedData {
            questions: questions_to_insert,
            answers: answers_to_insert,
        },
    }))
}

pub async fn get_questions_by_round(
    State(state): State<Arc<AppState>>,
    Path(round_id): Path<String>,
) -> Result<Json<QuestionsListResponse>, AppError> {
    let round_oid = ObjectId::from_str(&round_id).map_err(|_| AppError::BadRequest("Invalid round ID".into()))?;
    let questions_collection = state.db.collection::<Question>("questions");
    
    let options = mongodb::options::FindOptions::builder()
        .sort(doc! { "createdAt": -1 })
        .build();
    let mut cursor = questions_collection.find(doc! { "roundId": round_oid }).with_options(options).await?;
    
    let mut questions = Vec::new();
    use futures::StreamExt;
    while let Some(Ok(q)) = cursor.next().await {
        questions.push(q);
    }

    Ok(Json(QuestionsListResponse {
        success: true,
        message: "Successfully retrieved questions".into(),
        data: questions,
    }))
}

pub async fn get_question_by_id(
    State(state): State<Arc<AppState>>,
    Path(question_id): Path<String>,
) -> Result<Json<QuestionItemResponse>, AppError> {
    let q_oid = ObjectId::from_str(&question_id).map_err(|_| AppError::BadRequest("Invalid question ID".into()))?;
    let questions_collection = state.db.collection::<Question>("questions");

    let question = questions_collection.find_one(doc! { "_id": q_oid }).await?
        .ok_or_else(|| AppError::NotFound("Question not found".into()))?;

    Ok(Json(QuestionItemResponse {
        success: true,
        message: "Successfully retrieved question".into(),
        data: question,
    }))
}

pub async fn update_question(
    State(state): State<Arc<AppState>>,
    Path(question_id): Path<String>,
    Json(payload): Json<UpdateQuestionRequest>,
) -> Result<Json<QuestionItemResponse>, AppError> {
    let q_oid = ObjectId::from_str(&question_id).map_err(|_| AppError::BadRequest("Invalid ID".into()))?;

    let questions_collection = state.db.collection::<Question>("questions");
    let options = mongodb::options::FindOneAndUpdateOptions::builder()
        .return_document(mongodb::options::ReturnDocument::After)
        .build();

    let mut update_doc = doc! {};
    if let Some(q) = payload.question {
        update_doc.insert("question", q);
    }

    if update_doc.is_empty() {
        return get_question_by_id(State(state), Path(question_id)).await;
    }

    let updated = questions_collection.find_one_and_update(
        doc! { "_id": q_oid },
        doc! { "$set": update_doc },
    ).with_options(options).await?
    .ok_or_else(|| AppError::NotFound("Question not found".into()))?;

    Ok(Json(QuestionItemResponse {
        success: true,
        message: "Question successfully updated".into(),
        data: updated,
    }))
}

pub async fn delete_question(
    State(state): State<Arc<AppState>>,
    Path(question_id): Path<String>,
) -> Result<Json<QuestionItemResponse>, AppError> {
    let q_oid = ObjectId::from_str(&question_id).map_err(|_| AppError::BadRequest("Invalid ID".into()))?;
    let questions_collection = state.db.collection::<Question>("questions");

    let deleted = questions_collection.find_one_and_delete(doc! {"_id": q_oid}).await?
        .ok_or_else(|| AppError::NotFound("Question not found".into()))?;

    Ok(Json(QuestionItemResponse {
        success: true,
        message: "Question successfully deleted".into(),
        data: deleted,
    }))
}

pub async fn delete_questions_by_round(
    State(state): State<Arc<AppState>>,
    Path(round_id): Path<String>,
) -> Result<Json<GeneralResponse>, AppError> {
    let round_oid = ObjectId::from_str(&round_id).map_err(|_| AppError::BadRequest("Invalid round ID".into()))?;
    let questions_collection = state.db.collection::<Question>("questions");

    let result = questions_collection.delete_many(doc! {"roundId": round_oid}).await?;

    if result.deleted_count == 0 {
        return Err(AppError::NotFound("No questions found for this round".into()));
    }

    Ok(Json(GeneralResponse {
        success: true,
        message: format!("{} questions successfully deleted", result.deleted_count),
    }))
}


pub fn router(state: Arc<AppState>) -> Router<Arc<AppState>> {
    let admin_only = Router::new()
        .route("/createQuestions", post(create_questions_with_answers))
        .route("/:questionId", patch(update_question).delete(delete_question))
        .route("/round/:roundId", delete(delete_questions_by_round))
        .route_layer(middleware::from_fn(authorize_admin));

    let generic_auth = Router::new()
        .route("/round/:roundId", get(get_questions_by_round))
        .route("/:questionId", get(get_question_by_id));

    Router::new()
        .merge(admin_only)
        .merge(generic_auth)
        .route_layer(middleware::from_fn_with_state(state, authenticate))
}
