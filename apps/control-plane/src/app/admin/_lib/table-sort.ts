import type { TableSortDirection } from "@/components/ui/table";

export type TableSortState<Key extends string> = {
  key: Key;
  direction: TableSortDirection;
};

export type TableSortValue = string | number | boolean | null | undefined;

const textCollator = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: "base",
});

export function nextTableSort<Key extends string>(
  current: TableSortState<Key>,
  key: Key,
  firstDirection: TableSortDirection = "asc"
): TableSortState<Key> {
  if (current.key !== key) {
    return { key, direction: firstDirection };
  }

  return {
    key,
    direction: current.direction === "asc" ? "desc" : "asc",
  };
}

export function sortTableRows<Item>(
  items: Item[],
  direction: TableSortDirection,
  getValue: (item: Item) => TableSortValue
): Item[] {
  const multiplier = direction === "asc" ? 1 : -1;

  return [...items].sort((left, right) => {
    const leftValue = getValue(left);
    const rightValue = getValue(right);

    if (leftValue == null) return rightValue == null ? 0 : 1;
    if (rightValue == null) return -1;

    let result: number;
    if (typeof leftValue === "number" && typeof rightValue === "number") {
      result = leftValue - rightValue;
    } else if (typeof leftValue === "boolean" && typeof rightValue === "boolean") {
      result = Number(leftValue) - Number(rightValue);
    } else {
      result = textCollator.compare(String(leftValue), String(rightValue));
    }

    return result * multiplier;
  });
}
