import { SubscriptionService } from "@/modules/subscription/application/usecases";
import { KvSubscriptionRepository } from "@/modules/subscription/infrastructure/kvRepository";
import { kvBackendName } from "@/modules/subscription/infrastructure/kvClient";
import { listConverterTargets } from "@/modules/subscription/infrastructure/converterTargets";

const repository = new KvSubscriptionRepository();
const service = new SubscriptionService(repository, listConverterTargets);

export function getSubscriptionService(): SubscriptionService {
  return service;
}

export function getBackendInfo(): { kvBackend: string } {
  return { kvBackend: kvBackendName() };
}

