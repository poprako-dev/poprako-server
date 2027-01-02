//! Comic handlers: CRUD, cover upload flow, and immutable archiving.
#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::extract::{Extension, Json, Path, State};
use axum::http::StatusCode;
use axum_extra::extract::Query;
use tokio::sync::Semaphore;
use tracing::instrument;

use crate::api::http::handler::util::ensure_path_matches_body_id;

#[cfg(feature = "swagger")]
use crate::api::http::result::HttpBody;

use crate::api::http::object::comic::{
    AllocComicCoverBody, AllocComicCoverPayload, ComicInfoObj, ComicListQuery,
    CreateComicBody, CreateComicPayload, GetComicInfoQuery,
    ListComicInfosQuery, MarkComicCoverUploadedBody, PutComicTagsBody,
    UpdateComicInfoBody,
};
use crate::api::http::object::comic_archive::{
    ArchiveComicPayload, ExportComicArchivesPayload, ExportComicArchivesQuery,
};
use crate::api::http::object::comic_list::ListComicInfosPayload;
use crate::api::http::result::{
    AcceptInto as _, HttpNoContent, HttpResult, no_content,
};
use crate::api::http::state::AppHarn;
use crate::data::instr::comic::PutComicTagsInstr;
use crate::model::shared::user::UserToken;
use crate::part::nucl::{ReptRead, Serial};
use crate::part_impl::repo::RdbRepo;
use crate::shared::RdbContext;
use crate::usecase::comic::{
    alloc as comic_alloc_usecase, cover as comic_cover_usecase,
    list as comic_list_usecase,
};
use crate::usecase::{
    comic as comic_usecase, comic_archive as comic_archive_usecase,
};

/// `GET /api/v1/teams/{team_id}/comic-archives/export` — export archive month slots.
#[cfg_attr(feature = "swagger", utoipa::path(
    get,
    path = "/api/v1/teams/{team_id}/comic-archives/export",
    tag = "comics",
    params(
        ("team_id" = String, Path, description = "Team ID"),
        ExportComicArchivesQuery,
    ),
    responses(
        (status = 200, description = "Archive \
        JSON strings grouped by UTC month",
            body = HttpBody<ExportComicArchivesPayload>),
        (status = 403, description = "No perm to export this team's archives"),
        (status = 422, description = "Invalid month selection"),
        (status = 503, description = "Export capacity or configured \
            resource budget unavailable"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn export_archives(
    State(harn): State<AppHarn>,
    Path(team_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
    Extension(admission): Extension<Arc<Semaphore>>,
    Query(instr): Query<ExportComicArchivesQuery>,
) -> HttpResult<ExportComicArchivesPayload> {
    //
    Ok(
        comic_archive_usecase::export::<_, RdbContext<ReptRead>, RdbRepo>(
            (
                harn.nucl().rept_read(),
                harn.repo(),
                &harn.config().comic_archive_export,
                &admission,
            ),
            user_token,
            team_id,
            instr.into(),
        )
        .await?
        .accept_into(StatusCode::OK),
    )
}

/// `POST /api/v1/comics` — create a comic (and its first chapter).
#[cfg_attr(feature = "swagger", utoipa::path(
    post,
    path = "/api/v1/comics",
    tag = "comics",
    request_body = CreateComicBody,
    responses(
        (status = 201, description = "Comic \
        created", body = HttpBody<CreateComicPayload>),
        (status = 403, description = "No perm to create comics in this \
        workset"),
        (status = 404, description = "Workset not found"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn create(
    State(harn): State<AppHarn>,
    Extension(user_token): Extension<UserToken>,
    Json(instr): Json<CreateComicBody>,
) -> HttpResult<CreateComicPayload> {
    //
    Ok(comic_usecase::create::<_, RdbContext<ReptRead>, RdbRepo>(
        (harn.nucl().rept_read(), harn.repo()),
        user_token,
        instr.into(),
    )
    .await?
    .accept_into(StatusCode::CREATED))
}

/// `GET /api/v1/worksets/{workset_id}/comics` — list comics in a workset.
#[cfg_attr(feature = "swagger", utoipa::path(
    get,
    path = "/api/v1/worksets/{workset_id}/comics",
    tag = "comics",
    description = "Lists active and archived comics in a workset with \
    optional title, lifecycle, and workflow-stage filters. `incl` embeds \
    related rows and `with` populates parallel derived rows.",
    params(("workset_id" = String, Path, description = "Workset ID"),
        ComicListQuery),
    responses(
        (status = 200, description = "Comics \
        listed", body = HttpBody<ListComicInfosPayload>),
        (status = 403, description = "No perm to list comics in this workset"),
        (status = 422, description = "Invalid query option combination or \
        workflow-stage filter"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn list_infos(
    State(harn): State<AppHarn>,
    Path(workset_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
    Query(query): Query<ComicListQuery>,
) -> HttpResult<ListComicInfosPayload> {
    //
    let instr = ListComicInfosQuery {
        workset_id,
        fuzzy_title: query.fuzzy_title,
        stages: query.stages,
        status: query.status,
        incl: query.incl,
        r#with: query.r#with,
        offset: query.offset,
        limit: query.limit,
    };

    Ok(
        comic_list_usecase::list_infos::<RdbContext<ReptRead>, RdbRepo, _>(
            (harn.repo(), harn.obj_dept()),
            user_token,
            instr.into(),
        )
        .await?
        .accept_into(StatusCode::OK),
    )
}

/// `GET /api/v1/comics/{comic_id}` — fetch a comic by id.
#[cfg_attr(feature = "swagger", utoipa::path(
    get,
    path = "/api/v1/comics/{comic_id}",
    tag = "comics",
    params(("comic_id" = String, Path, description = "Comic ID"),
        GetComicInfoQuery),
    responses(
        (status = 200, description = "Comic \
        info retrieved", body = HttpBody<ComicInfoObj>),
        (status = 403, description = "No perm to view this comic"),
        (status = 404, description = "Comic not found"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn get_info(
    State(harn): State<AppHarn>,
    Path(comic_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
    Query(instr): Query<GetComicInfoQuery>,
) -> HttpResult<ComicInfoObj> {
    //
    Ok(comic_usecase::get_info::<RdbContext<ReptRead>, RdbRepo, _>(
        (harn.repo(), harn.obj_dept()),
        user_token,
        comic_id,
        instr.into(),
    )
    .await?
    .accept_into(StatusCode::OK))
}

/// `PUT /api/v1/comics/{comic_id}` — update a comic's profile.
#[cfg_attr(feature = "swagger", utoipa::path(
    put,
    path = "/api/v1/comics/{comic_id}",
    tag = "comics",
    params(("comic_id" = String, Path, description = "Comic ID")),
    request_body = UpdateComicInfoBody,
    responses(
        (status = 204, description = "Comic updated"),
        (status = 422, description = "Path id does not match body id"),
        (status = 403, description = "No perm to update this comic"),
        (status = 404, description = "Comic not found"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn update_info(
    State(harn): State<AppHarn>,
    Path(comic_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
    Json(instr): Json<UpdateComicInfoBody>,
) -> HttpNoContent {
    //
    ensure_path_matches_body_id(&comic_id, &instr.id)?;

    comic_usecase::update_info::<RdbContext<ReptRead>, RdbRepo>(
        (harn.repo(),),
        user_token,
        instr.into(),
    )
    .await?;

    Ok(no_content())
}

/// `POST /api/v1/comics/{comic_id}/cover/alloc` — allocate a cover upload slot.
#[cfg_attr(feature = "swagger", utoipa::path(
    post,
    path = "/api/v1/comics/{comic_id}/cover/alloc",
    tag = "comics",
    params(("comic_id" = String, Path, description = "Comic ID")),
    request_body = AllocComicCoverBody,
    responses(
        (status = 200, description = "Cover \
        upload URL allocated", body = HttpBody<AllocComicCoverPayload>),
        (status = 403, description = "No perm to modify this comic's cover"),
        (status = 404, description = "Comic not found"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn alloc_cover(
    State(harn): State<AppHarn>,
    Path(comic_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
    Json(instr): Json<AllocComicCoverBody>,
) -> HttpResult<AllocComicCoverPayload> {
    //
    Ok(comic_alloc_usecase::alloc_cover::<_, RdbContext<ReptRead>, RdbRepo, _>(
        (
            harn.nucl().rept_read(),
            harn.repo(),
            harn.obj_dept(),
            &harn.config().image,
        ),
        user_token,
        comic_id,
        instr.into(),
    )
    .await?.accept_into(StatusCode::OK))
}

/// `POST /api/v1/comics/{comic_id}/cover/mark-uploaded` — confirm a cover upload.
#[cfg_attr(feature = "swagger", utoipa::path(
    post,
    path = "/api/v1/comics/{comic_id}/cover/mark-uploaded",
    tag = "comics",
    params(("comic_id" = String, Path, description = "Comic ID")),
    request_body = MarkComicCoverUploadedBody,
    responses(
        (status = 204, description = "Cover upload confirmed"),
        (status = 403, description = "No perm to modify this comic's cover"),
        (status = 404, description = "Comic not found"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn mark_cover_uploaded(
    State(harn): State<AppHarn>,
    Path(comic_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
    Json(instr): Json<MarkComicCoverUploadedBody>,
) -> HttpNoContent {
    //
    comic_cover_usecase::mark_uploaded::<RdbContext<ReptRead>, RdbRepo, _>(
        (harn.repo(), harn.obj_dept()),
        user_token,
        comic_id,
        instr.into(),
    )
    .await?;

    Ok(no_content())
}

/// `POST /api/v1/comics/{comic_id}/archive` — archive one comic and clear its active data.
#[cfg_attr(feature = "swagger", utoipa::path(
    post,
    path = "/api/v1/comics/{comic_id}/archive",
    tag = "comics",
    params(("comic_id" = String, Path, description = "Comic ID")),
    responses(
        (status = 201, description = "Comic \
        archived", body = HttpBody<ArchiveComicPayload>),
        (status = 403, description = "No perm to archive this comic"),
        (status = 404, description = "Comic not found"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn archive(
    State(harn): State<AppHarn>,
    Path(comic_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
) -> HttpResult<ArchiveComicPayload> {
    //
    Ok(
        comic_archive_usecase::archive::<_, RdbContext<Serial>, RdbRepo, _>(
            (harn.nucl().serial(), harn.repo(), harn.obj_dept()),
            user_token,
            comic_id,
        )
        .await?
        .accept_into(StatusCode::CREATED),
    )
}

/// `DELETE /api/v1/comics/{comic_id}` — delete a comic and descendants.
#[cfg_attr(feature = "swagger", utoipa::path(
    delete,
    path = "/api/v1/comics/{comic_id}",
    tag = "comics",
    params(("comic_id" = String, Path, description = "Comic ID")),
    responses(
        (status = 204, description = "Comic deleted"),
        (status = 403, description = "No perm to delete this comic"),
        (status = 404, description = "Comic not found"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn delete(
    State(harn): State<AppHarn>,
    Path(comic_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
) -> HttpNoContent {
    //
    comic_usecase::delete::<_, RdbContext<Serial>, RdbRepo>(
        (harn.nucl().serial(), harn.repo()),
        user_token,
        comic_id,
    )
    .await?;

    Ok(no_content())
}

/// Replace the comic's tags. Owning team administrator only.
#[cfg_attr(feature = "swagger", utoipa::path(
    put,
    path = "/api/v1/comics/{comic_id}/tags",
    tag = "comics",
    params(("comic_id" = String, Path, description = "Comic ID")),
    request_body = PutComicTagsBody,
    responses(
        (status = 204, description = "Tags replaced"),
        (status = 403, description = "Owning team administrator required"),
        (status = 409, description = "Transaction conflict"),
        (status = 422, description = "Comic not found or archived, or \
        duplicate tags"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn put_tags(
    State(harn): State<AppHarn>,
    Path(comic_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
    Json(body): Json<PutComicTagsBody>,
) -> HttpNoContent {
    //
    comic_usecase::set_tags::<_, RdbContext<ReptRead>, RdbRepo>(
        (harn.nucl().rept_read(), harn.repo()),
        user_token,
        comic_id,
        body.try_into()?,
    )
    .await?;

    Ok(no_content())
}

/// Clear the comic's tags. Owning team administrator only.
#[cfg_attr(feature = "swagger", utoipa::path(
    delete,
    path = "/api/v1/comics/{comic_id}/tags",
    tag = "comics",
    params(("comic_id" = String, Path, description = "Comic ID")),
    responses(
        (status = 204, description = "Tags cleared"),
        (status = 403, description = "Owning team administrator required"),
        (status = 409, description = "Transaction conflict"),
        (status = 422, description = "Comic not found or archived"),
    ),
))]
#[instrument(level = "info", skip_all)]
pub async fn delete_tags(
    State(harn): State<AppHarn>,
    Path(comic_id): Path<String>,
    Extension(user_token): Extension<UserToken>,
) -> HttpNoContent {
    //
    comic_usecase::set_tags::<_, RdbContext<ReptRead>, RdbRepo>(
        (harn.nucl().rept_read(), harn.repo()),
        user_token,
        comic_id,
        PutComicTagsInstr::default(),
    )
    .await?;

    Ok(no_content())
}
