import { useId } from "react";
import { useTranslation } from "react-i18next";

import type { BuyingStance, NegotiationPolicy, SellingStance } from "../../store/types";
import { Card, CardBody, Checkbox, Select } from "../ui";

interface NegotiationPolicyCardProps {
  /** Absent in a career that never set one: the backend negotiates as balanced. */
  policy: NegotiationPolicy | undefined;
  busy: boolean;
  onSave: (policy: NegotiationPolicy) => void;
}

const DEFAULT_POLICY: NegotiationPolicy = {
  selling: "balanced",
  buying: "balanced",
  preferred_squad_size: 25,
  secure_replacements: true,
};

const SELLING: SellingStance[] = ["flexible", "balanced", "firm", "veryFirm"];
const BUYING: BuyingStance[] = ["economical", "balanced", "ambitious"];
/** The sizes the backend accepts. */
const SIZES = Array.from({ length: 11 }, (_, index) => 20 + index);

/** How the staff negotiates and how big a squad it keeps. What it may do alone is set elsewhere. */
export default function NegotiationPolicyCard({
  policy = DEFAULT_POLICY,
  busy,
  onSave,
}: NegotiationPolicyCardProps) {
  const { t } = useTranslation();
  const id = useId();
  const label = (key: string) => t(`staff.delegation.policy.${key}`);
  // Not disabled while saving: a disabled control drops the keyboard that is on it. A second
  // change made before the first is saved is ignored instead.
  const save = (next: NegotiationPolicy) => {
    if (!busy) onSave(next);
  };

  return (
    <Card>
      <CardBody className="flex flex-col gap-3">
        <div>
          <h3 className="font-heading text-lead uppercase tracking-label text-fg">
            {label("title")}
          </h3>
          <p className="mt-1 text-caption text-fg-muted">{label("intro")}</p>
        </div>
        <div className="grid gap-3 sm:grid-cols-3">
          <div className="grid content-start gap-1 text-body">
            <span id={`${id}-selling`} className="text-fg-muted">
              {label("selling")}
            </span>
            <Select
              aria-labelledby={`${id}-selling`}
              aria-describedby={`${id}-selling-note`}
              fullWidth
              value={policy.selling}
              onChange={(event) =>
                save({ ...policy, selling: event.target.value as SellingStance })
              }
            >
              {SELLING.map((stance) => (
                <option key={stance} value={stance}>
                  {label(`sellingStance.${stance}`)}
                </option>
              ))}
            </Select>
            <span id={`${id}-selling-note`} className="text-caption text-fg-muted">
              {label(`sellingNote.${policy.selling}`)}
            </span>
          </div>
          <div className="grid content-start gap-1 text-body">
            <span id={`${id}-buying`} className="text-fg-muted">
              {label("buying")}
            </span>
            <Select
              aria-labelledby={`${id}-buying`}
              aria-describedby={`${id}-buying-note`}
              fullWidth
              value={policy.buying}
              onChange={(event) => save({ ...policy, buying: event.target.value as BuyingStance })}
            >
              {BUYING.map((stance) => (
                <option key={stance} value={stance}>
                  {label(`buyingStance.${stance}`)}
                </option>
              ))}
            </Select>
            <span id={`${id}-buying-note`} className="text-caption text-fg-muted">
              {label(`buyingNote.${policy.buying}`)}
            </span>
          </div>
          <div className="grid content-start gap-1 text-body">
            <span id={`${id}-size`} className="text-fg-muted">
              {label("size")}
            </span>
            <Select
              aria-labelledby={`${id}-size`}
              aria-describedby={`${id}-size-note`}
              fullWidth
              value={String(policy.preferred_squad_size)}
              onChange={(event) =>
                save({ ...policy, preferred_squad_size: Number(event.target.value) })
              }
            >
              {SIZES.map((size) => (
                <option key={size} value={String(size)}>
                  {size}
                </option>
              ))}
            </Select>
            <span id={`${id}-size-note`} className="text-caption text-fg-muted">
              {label("sizeNote")}
            </span>
          </div>
        </div>
        <div className="flex items-start gap-2 text-body text-fg">
          <Checkbox
            id={`${id}-secure`}
            aria-label={label("secure")}
            aria-describedby={`${id}-secure-note`}
            checked={policy.secure_replacements}
            onChange={(event) => save({ ...policy, secure_replacements: event.target.checked })}
          />
          <div>
            <label htmlFor={`${id}-secure`} className="block font-medium">
              {label("secure")}
            </label>
            <span id={`${id}-secure-note`} className="block text-caption text-fg-muted">
              {label("secureNote")}
            </span>
          </div>
        </div>
      </CardBody>
    </Card>
  );
}
