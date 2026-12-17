CREATE TABLE "platform"."event_queue" (
  "event_id" uuid NOT NULL,
  "handler" text NOT NULL,
  "body" jsonb NOT NULL,
  "attempts" integer NOT NULL DEFAULT 0,
  "visible_at" timestamp with time zone NOT NULL DEFAULT now(),
  "enqueued_at" timestamp with time zone NOT NULL DEFAULT now(),
  "dead_lettered_at" timestamp with time zone,
  PRIMARY KEY ("event_id", "handler")
);

CREATE INDEX "event_queue_ready_idx" ON "platform"."event_queue"("visible_at")
WHERE "dead_lettered_at" IS NULL;
