BEGIN;

ALTER TABLE "account"."account"
    ADD COLUMN IF NOT EXISTS "execution_id_aux" TEXT;

COMMIT;

