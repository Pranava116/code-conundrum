use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use axum_extra::extract::CookieJar;
use std::sync::Arc;
use mongodb::bson::doc;
use std::str::FromStr;

use crate::{
    state::AppState,
    error::AppError,
    models::{user::{User, UserRole}, team::Team},
    utils::jwt::verify_token,
};

pub async fn authenticate(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let token = jar.get("jwt").map(|c| c.value().to_string());

    let token = match token {
        Some(t) => t,
        None => return Err(AppError::Unauthorized("Not authorized, no token".into())),
    };

    let secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| "secret".into());
    
    let claims = match verify_token(&token, &secret) {
        Ok(c) => c,
        Err(_) => return Err(AppError::Unauthorized("Not authorized, token failed".into())),
    };

    let user_oid = match mongodb::bson::oid::ObjectId::from_str(&claims.user_id) {
        Ok(oid) => oid,
        Err(_) => return Err(AppError::Unauthorized("Invalid token payload".into())),
    };

    let users_collection = state.db.collection::<User>("users");
    let user = users_collection.find_one(doc! { "_id": user_oid }).await?
        .ok_or_else(|| AppError::Unauthorized("Not authorized, user not found".into()))?;

    // Check ban status for TEAM roles
    if let UserRole::TEAM = user.role {
        if user.banned {
            // In a real app we'd clear the cookie here, but for Axum middleware 
            // returning an Error response is cleaner. We can set a Set-Cookie header if needed.
            return Err(AppError::Forbidden("Team is banned".into()));
        }

        if let Some(team_id) = user.team_id {
            let teams_collection = state.db.collection::<Team>("teams");
            let team = teams_collection.find_one(doc! { "_id": team_id }).await?;
            if let Some(t) = team {
                if t.banned {
                    return Err(AppError::Forbidden("Team is banned".into()));
                }
            }
        }
    }

    // Attach user to extensions for downstream handlers
    req.extensions_mut().insert(user);
    
    Ok(next.run(req).await)
}

pub async fn authorize_admin(
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let user = req.extensions().get::<User>()
        .ok_or_else(|| AppError::Unauthorized("Not authorized".into()))?;

    if let UserRole::ADMIN = user.role {
        Ok(next.run(req).await)
    } else {
        Err(AppError::Unauthorized("Not authorized as an admin".into()))
    }
}
