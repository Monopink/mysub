"use client";

import type { ReactNode } from "react";
import Link from "next/link";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";

export function RowActions({
  children,
  label = "More actions",
}: {
  children: ReactNode;
  label?: string;
}) {
  return (
    <div className="flex items-center justify-end gap-2 whitespace-nowrap">
      {children ? (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="outline" className="size-9 px-0" aria-label={label} title={label}>
              <svg aria-hidden="true" viewBox="0 0 24 24" className="size-4" fill="currentColor">
                <circle cx="5" cy="12" r="1.5" />
                <circle cx="12" cy="12" r="1.5" />
                <circle cx="19" cy="12" r="1.5" />
              </svg>
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {children as ReactNode}
          </DropdownMenuContent>
        </DropdownMenu>
      ) : null}
    </div>
  );
}

export function RowActionItem({
  children,
  onSelect,
  href,
  destructive = false,
  disabled = false,
}: {
  children: ReactNode;
  onSelect?: () => void;
  href?: string;
  destructive?: boolean;
  disabled?: boolean;
}) {
  return (
    <DropdownMenuItem
      disabled={disabled}
      onSelect={onSelect}
      className={destructive ? "text-[var(--danger)] focus:text-[var(--danger)]" : undefined}
      asChild={Boolean(href)}
    >
      {href ? <Link href={href}>{children}</Link> : children}
    </DropdownMenuItem>
  );
}
