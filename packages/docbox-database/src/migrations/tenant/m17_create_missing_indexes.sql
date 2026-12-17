-- Foreign keys without an index on the referencing column, every delete
-- of the referenced row otherwise scans the whole referencing table

-- "docbox_files"."parent_id" (ON DELETE SET NULL), also used by
-- resolve_files_by_parent_file_with_extra
CREATE INDEX IF NOT EXISTS idx_files_parent_id
ON "docbox_files" ("parent_id");

-- "docbox_presigned_upload_tasks"."parent_id" (ON DELETE SET NULL)
CREATE INDEX IF NOT EXISTS idx_presigned_upload_tasks_parent_id
ON "docbox_presigned_upload_tasks" ("parent_id");

-- "docbox_tasks"."document_box" (ON DELETE CASCADE)
CREATE INDEX IF NOT EXISTS idx_tasks_document_box
ON "docbox_tasks" ("document_box");

-- Lookup of a presigned upload task by its file key when an upload completes
CREATE INDEX IF NOT EXISTS idx_presigned_upload_tasks_file_key
ON "docbox_presigned_upload_tasks" ("file_key");

-- Purging expired presigned upload tasks
CREATE INDEX IF NOT EXISTS idx_presigned_upload_tasks_expires_at
ON "docbox_presigned_upload_tasks" ("expires_at");

-- Purging expired tasks
CREATE INDEX IF NOT EXISTS idx_tasks_created_at
ON "docbox_tasks" ("created_at");

-- Paginated document box listing ordered by creation date
CREATE INDEX IF NOT EXISTS idx_boxes_created_at
ON "docbox_boxes" ("created_at" DESC);
