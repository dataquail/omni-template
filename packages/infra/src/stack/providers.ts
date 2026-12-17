import * as Cloudflare from "@alchemy.run/cloudflare";
import * as Neon from "@alchemy.run/neon";
import type * as Alchemy from "alchemy";
import * as Layer from "effect/Layer";

type StackProviderServices =
  | Layer.Success<ReturnType<typeof Cloudflare.providers>>
  | Layer.Success<ReturnType<typeof Neon.providers>>;

export const stackProviders: Layer.Layer<StackProviderServices, never, Alchemy.StackServices> =
  Cloudflare.providers().pipe(Layer.provideMerge(Neon.providers()));
