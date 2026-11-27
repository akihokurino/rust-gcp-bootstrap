# GCP infrastructure

`bootstrap/` creates the versioned GCS state bucket. `dev/` configures the GCS backend and instantiates the reusable `common/` module. The module provisions Firebase Auth, a protected Firestore Native database, private GCS storage, Artifact Registry, Cloud Run, Pub/Sub, Cloud Tasks, and the runtime service accounts. Set a cron expression to create the optional Cloud Scheduler job.

## Validate locally

```sh
mise install
mise run infra:check
```

The check installs the locked providers with backend initialization disabled, then runs `terraform validate` for both roots.

## Create the infrastructure

Use a billing-enabled Google Cloud project and a Google account with permission to provision these resources. Accept the Firebase Terms of Service for that account in the [Firebase Console](https://console.firebase.google.com/) before applying. Run the commands from the repository root. Set `PROJECT_ID` to your project ID.

```sh
mise exec -- gcloud auth login --update-adc
mise exec -- gcloud services enable serviceusage.googleapis.com cloudresourcemanager.googleapis.com --project="$PROJECT_ID"
mise exec -- terraform -chdir=infra/bootstrap init
mise exec -- terraform -chdir=infra/bootstrap apply -var="project_id=$PROJECT_ID"
mise exec -- terraform -chdir=infra/bootstrap output -raw state_bucket
```

Keep the bootstrap state in a protected location. Copy `infra/dev/backend.hcl.example` to `infra/dev/backend.hcl`, and set its `bucket` to the output above. Copy `infra/dev/terraform.tfvars.example` to `infra/dev/terraform.tfvars` and set the project ID. Both local configuration files are ignored by Git. For pre-existing resources, import them into the matching Terraform addresses before applying.

```sh
mise exec -- terraform -chdir=infra/dev init -backend-config=backend.hcl
mise exec -- terraform -chdir=infra/dev plan -out=dev.tfplan
mise exec -- terraform -chdir=infra/dev apply dev.tfplan
```

Leave `image` unset on the first apply. Terraform creates the prerequisites, including Artifact Registry. Cloud Run and image-dependent delivery resources are created once the image is set.

## Publish the image and deploy

Authenticate Docker to the Artifact Registry hostname in the `image_repository` output, then build and push the image.

```sh
IMAGE_REPOSITORY="$(mise exec -- terraform -chdir=infra/dev output -raw image_repository)"
mise exec -- gcloud auth configure-docker "${IMAGE_REPOSITORY%%/*}"
IMAGE="$IMAGE_REPOSITORY:dev"
mise exec -- make image IMAGE="$IMAGE"
mise exec -- docker push "$IMAGE"
```

Set `image` in `infra/dev/terraform.tfvars` to the published image URI with the digest printed by `docker push`. Run the `plan` and `apply` commands above again. The `service_url` output gives the public API URL. Terraform manages the image revisions by reading the `image` value on each apply.

Set `cors_allowed_origins` to the exact frontend origins for API requests and signed GCS uploads. Set `firebase_authorized_domains` to the frontend hostnames used by Firebase Auth. Admin GraphQL requires a verified email listed in `admin_emails`. Worker and batch invocation are limited by Cloud Run IAM.

For SendGrid or Sentry, create the secret and add an enabled version in Secret Manager. Set `sendgrid_api_key_secret` or `sentry_dsn_secret` to the corresponding secret IDs in the project. Terraform grants the API account access and passes references to Cloud Run. It uses secret IDs in configuration and state.
