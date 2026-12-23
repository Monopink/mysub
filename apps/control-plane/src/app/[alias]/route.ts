import {
  aliasFailureResponse,
  renderAliasSubscription,
} from "@/modules/subscription/interface/subscriptionRender";

type RouteContext = {
  params: Promise<{ alias: string }>;
};

export async function GET(request: Request, context: RouteContext) {
  const { alias } = await context.params;
  return renderAliasSubscription(request, alias);
}

export function HEAD() {
  return aliasFailureResponse();
}

export function POST() {
  return aliasFailureResponse();
}

export function PUT() {
  return aliasFailureResponse();
}

export function PATCH() {
  return aliasFailureResponse();
}

export function DELETE() {
  return aliasFailureResponse();
}

export function OPTIONS() {
  return aliasFailureResponse();
}

