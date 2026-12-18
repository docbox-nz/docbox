-- Foreign keys commonly used to retrieve rows 

CREATE INDEX IF NOT EXISTS idx_files_parent_id
ON "docbox_files" ("parent_id");

CREATE INDEX IF NOT EXISTS idx_presigned_upload_tasks_parent_id
ON "docbox_presigned_upload_tasks" ("parent_id");

CREATE INDEX IF NOT EXISTS idx_tasks_document_box
ON "docbox_tasks" ("document_box");

-- General indexes for columns used to retrieve rows without their IDs

CREATE INDEX IF NOT EXISTS idx_presigned_upload_tasks_file_key
ON "docbox_presigned_upload_tasks" ("file_key");

-- Indexes for results retrieved by timestamps to avoid scanning the whole table

CREATE INDEX IF NOT EXISTS idx_presigned_upload_tasks_expires_at
ON "docbox_presigned_upload_tasks" ("expires_at");

CREATE INDEX IF NOT EXISTS idx_tasks_created_at
ON "docbox_tasks" ("created_at");

CREATE INDEX IF NOT EXISTS idx_boxes_created_at
ON "docbox_boxes" ("created_at" DESC);
