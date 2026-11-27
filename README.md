# Rust App Template For GCP

Actix Web and async-graphql on Cloud Run, with Firestore repositories and Firebase Auth via Application Default Credentials. The GraphQL schema, user and order examples, signed URLs, and task examples follow `rust-aws-bootstrap`.

## Setup

```sh
mise install
mise exec -- lefthook install
cp .env.example .env
mise exec -- gcloud auth application-default login --impersonate-service-account "$SERVICE_ACCOUNT"
```

Set `SERVICE_ACCOUNT` to your development service account. The caller needs permission to impersonate it. Set `FIREBASE_PROJECT_ID` in `.env` to your development Firebase project. The example uses the Firestore emulator. Set `GOOGLE_CLOUD_PROJECT` to a development project and remove `FIRESTORE_EMULATOR_HOST` to use managed Firestore. Cloud Run uses its attached service account.

```sh
mise exec -- make run-local-db
mise exec -- make run-local-api
```

`GET /healthz` and the GraphQL `health` field are public. `/api/graphql` and `/api/admin/graphql` accept Firebase ID tokens as Bearer credentials. The admin API requires a verified email in `ADMIN_EMAILS` and an enabled Firebase account. Set `CORS_ALLOWED_ORIGINS` to the exact allowed browser origins. GraphQL Playground and introspection are available in local debug builds with `ENV=local`. Local debug authentication requires a loopback peer and Host, and only applies without an Authorization header.

| Setting | Purpose |
| --- | --- |
| `GOOGLE_CLOUD_PROJECT`, `FIRESTORE_DATABASE_ID` | Firestore project and database. The database defaults to `(default)`. |
| `FIREBASE_PROJECT_ID`, `ADMIN_EMAILS` | Firebase project and comma-separated administrator emails. An empty administrator list denies admin access. |
| `STORAGE_BUCKET`, `RESIZE_IMAGES` | Private GCS bucket and optional WebP resizing. Use the bucket name directly. |
| `PUBSUB_TOPIC` | Topic resource name `projects/PROJECT/topics/TOPIC`. |
| `CLOUD_TASKS_QUEUE`, `CLOUD_TASKS_HANDLER_URL`, `CLOUD_TASKS_INVOKER_SERVICE_ACCOUNT` | Queue resource name, private HTTP worker URL, and OIDC service account. |
| `SYNC_TASK_URL` | URL of the private synchronous Cloud Run worker. |
| `SENDGRID_API_KEY`, `FROM_EMAIL_ADDRESS`, `SENTRY_DSN` | Optional email and error reporting configuration. |

## Build and check

```sh
mise exec -- make check
mise exec -- make image
```

The image includes the API, a Pub/Sub push receiver, a Cloud Tasks receiver, the synchronous HTTP worker, and the batch job. The task demo mutations are available in local debug builds. The API listens on the Cloud Run `PORT`. HTTP workers accept `POST /`, and Cloud Run IAM controls invocation.

## Cloud Run

Create a Firestore Native database and enable Firebase Auth for your project. Grant the API service account the Google Cloud permissions it uses, including Firestore data access and Firebase account lookup. Enable Cloud Storage and grant object access plus IAM `signBlob` permission for signed URLs. For browser uploads and downloads, configure the bucket CORS policy for the frontend origins and the `PUT` and `GET` methods. Grant the API service account Pub/Sub publishing and Cloud Tasks enqueue permissions if you configure the task examples. Grant only the corresponding Pub/Sub, Cloud Tasks, or API caller identity the Cloud Run Invoker role on each worker.

Build and push the image to your Artifact Registry, then run `mise exec -- make deploy` with `IMAGE`, `GOOGLE_CLOUD_PROJECT`, `SERVICE_ACCOUNT`, `SERVICE`, and `REGION` set. Cloud Run environment variables and credentials are configured on the deployment. The API accepts anonymous traffic at the Cloud Run ingress and enforces Firebase authentication in GraphQL.

Use `make deploy-worker` with the worker binary as `WORKER` for a private Cloud Run service. Use `make deploy-batch` for a Cloud Run Job. The batch example accepts JSON in `TASK_PAYLOAD` and can be scheduled by an authorized Cloud Scheduler job.
