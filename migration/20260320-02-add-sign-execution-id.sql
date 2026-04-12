BEGIN;

ALTER TABLE "transaction"."transaction"
    ADD COLUMN IF NOT EXISTS "sign_execution_id" TEXT;

COMMIT;

