BEGIN;

ALTER TABLE "transaction"."transaction"
    ADD COLUMN IF NOT EXISTS "type" TEXT NOT NULL DEFAULT 'native_transfer',
    ADD COLUMN IF NOT EXISTS "gas_limit" BIGINT,
    ADD COLUMN IF NOT EXISTS "spender_address" TEXT,
    ADD COLUMN IF NOT EXISTS "token_address" TEXT,
    ADD COLUMN IF NOT EXISTS "token_amount" TEXT,
    ADD COLUMN IF NOT EXISTS "token_decimals" INTEGER,
    ADD COLUMN IF NOT EXISTS "data" TEXT,
    ADD COLUMN IF NOT EXISTS "meta" TEXT;

ALTER TABLE "transaction"."transaction"
    RENAME COLUMN "to_address" TO "recipient_address";

ALTER TABLE "transaction"."transaction"
    RENAME COLUMN "amount_wei" TO "value";

ALTER TABLE "transaction"."transaction"
    ALTER COLUMN "recipient_address" DROP NOT NULL;

CREATE INDEX IF NOT EXISTS "transaction_type_status_create_time"
    ON "transaction"."transaction" ("type", "status", "create_time");

CREATE INDEX IF NOT EXISTS "transaction_token_address_status_create_time"
    ON "transaction"."transaction" ("token_address", "status", "create_time");

CREATE INDEX IF NOT EXISTS "transaction_tx_hash"
    ON "transaction"."transaction" ("tx_hash");

COMMIT;
