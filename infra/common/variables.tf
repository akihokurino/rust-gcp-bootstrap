variable "project_id" {
  type = string
}

variable "region" {
  type = string
}

variable "name" {
  type = string
}

variable "image" {
  type = string
}

variable "firestore_database_id" {
  type = string
}

variable "admin_emails" {
  type = list(string)
}

variable "cors_allowed_origins" {
  type = list(string)
}

variable "firebase_authorized_domains" {
  type = list(string)
}

variable "resize_images" {
  type = bool
}

variable "from_email_address" {
  type = string
}

variable "sendgrid_api_key_secret" {
  type = string
}

variable "sentry_dsn_secret" {
  type = string
}

variable "batch_schedule" {
  type = string
}

variable "batch_schedule_paused" {
  type = bool
}
