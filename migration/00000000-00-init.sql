BEGIN TRANSACTION;

CREATE SCHEMA "account";
CREATE SCHEMA "transaction";

CREATE TABLE "account"."account"
(
    "id"   uuid    PRIMARY KEY,
    "generation" BIGINT NOT NULL DEFAULT 1,
    "order_no"   TEXT NOT NULL,
    "curve" TEXT NOT NULL,
    "algorithm" TEXT NOT NULL,
    "key_id" TEXT NOT NULL, -- 来自 cosigner
    "execution_id" TEXT, -- cosigner execution_id，key_id/address 映射
    "address" TEXT NOT NULL, -- 这个阶段只考虑evm地址，这里的address默认是evm地址，未来支持btc等其他地址类型时，需要新增字段或者拆表
    "public_key" TEXT NOT NULL, -- 来自 cosigner, 可以考虑不保存, 用户只需要知道地址或者account_id即可
    "create_time" TIMESTAMP WITH TIME ZONE NOT NULL,
    "update_time" TIMESTAMP WITH TIME ZONE NOT NULL
);

CREATE UNIQUE INDEX "account_idx_order_no"
    ON "account"."account" ("order_no");

-- account 与 chain id 为一对多关系
CREATE TABLE "account"."account_chain"
(
    "account_id" uuid NOT NULL,
    "chain_id" BIGINT NOT NULL,
    "enabled" BOOLEAN NOT NULL DEFAULT TRUE,
    "create_time" TIMESTAMP WITH TIME ZONE NOT NULL,
    "update_time" TIMESTAMP WITH TIME ZONE NOT NULL,
    CONSTRAINT "account_chain_fk_account"
        FOREIGN KEY ("account_id")
        REFERENCES "account"."account" ("id")
        ON DELETE CASCADE --- 可以考虑改成软删除
);

CREATE UNIQUE INDEX "account_chain_idx_account_id_chain_id"
    ON "account"."account_chain" ("account_id", "chain_id");

CREATE TABLE "transaction"."transaction"
(
    "id"   uuid    PRIMARY KEY,
    "generation" BIGINT NOT NULL DEFAULT 1,
    "order_no"   TEXT NOT NULL,
    "tx_id" TEXT NOT NULL, -- chain-processor 生成的交易ID

    "status" TEXT NOT NULL,
    "notify_status" TEXT NOT NULL DEFAULT 'pending',

    "payload" TEXT,
    "chain_id"   TEXT NOT NULL, -- 这里目前把用户的payload拆开完全保存下来了，这些信息在chain-processor中也会保存，可以考虑只存一个payload即可
    "from_address" TEXT,
    "to_address"   TEXT  NOT NULL,
    "amount_wei"   TEXT,
    "max_fee_per_gas" TEXT,
    "max_priority_fee_per_gas" TEXT,

    "payload_hash" TEXT, -- 交易 payload 的哈希值, 未签名版本，保存下来用于失败重试

    "signature_r" TEXT, -- 签名生成的相关信息，保存下来用于重试
    "signature_s" TEXT,
    "signature_v" BIGINT,

    "tx_hash" TEXT, -- 签名的的交易hash， 暂时保存下来作为依据
   
    "create_time" TIMESTAMP WITH TIME ZONE NOT NULL,
    "update_time" TIMESTAMP WITH TIME ZONE NOT NULL
);

CREATE UNIQUE INDEX "transaction_idx_order_no" 
    ON "transaction"."transaction" ("order_no");

CREATE UNIQUE INDEX "transaction_idx_tx_id" 
    ON "transaction"."transaction" ("tx_id");

CREATE INDEX "transaction_from_address_status" 
    ON "transaction"."transaction" ("from_address", "status", "create_time");

CREATE INDEX "transaction_status_notify_status"
    ON "transaction"."transaction" ("status", "notify_status");

COMMIT;