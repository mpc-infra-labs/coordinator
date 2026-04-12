BEGIN;

ALTER TABLE "account"."account"
    ADD COLUMN IF NOT EXISTS "creation_status" TEXT;

UPDATE "account"."account"
SET "creation_status" = 'completed'
WHERE "creation_status" IS NULL;

ALTER TABLE "account"."account"
    ALTER COLUMN "creation_status" SET NOT NULL;

COMMIT;
