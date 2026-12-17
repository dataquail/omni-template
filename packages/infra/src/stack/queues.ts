import * as Cloudflare from "@alchemy.run/cloudflare";

export const domainEventsQueue = Cloudflare.Queues.Queue("domain-events");

export const domainEventsDeadLetterQueue = Cloudflare.Queues.Queue("domain-events-dlq");
