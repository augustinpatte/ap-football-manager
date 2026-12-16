type ListFormatOptions = {
  style?: "long" | "short" | "narrow";
  type?: "conjunction" | "disjunction" | "unit";
};

type ListFormatConstructor = new (
  locales?: string,
  options?: ListFormatOptions,
) => { format(items: string[]): string };

/**
 * Items joined the way `language` writes a list. `Intl.ListFormat` is newer than the compile
 * target, so it is read where the runtime has it; a runtime without it joins with commas.
 */
export function formatList(
  items: string[],
  language: string | undefined,
  options: ListFormatOptions = { style: "long", type: "conjunction" },
): string {
  const ListFormat = (Intl as typeof Intl & { ListFormat?: ListFormatConstructor }).ListFormat;
  return ListFormat
    ? new ListFormat(language || undefined, options).format(items)
    : items.join(", ");
}
