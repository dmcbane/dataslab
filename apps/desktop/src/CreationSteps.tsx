import { useState } from "react";
import { t } from "./lang";
import { STEPS } from "./names";
import { Section } from "./Section";
import { type Change, StepBody } from "./steps";
import type { Content } from "./types/Content";
import type { Creation } from "./types/Creation";
import type { Review } from "./types/Review";
import type { Step } from "./types/Step";

/** The steps of the book that make a character of level 1. */
export function CreationSteps(props: {
  creation: Creation;
  review: Review;
  content: Content;
  locked: boolean;
  /** Gear and credits are tracked during play. */
  gearLocked: boolean;
  change: Change;
  onRandom: (step: Step) => void;
}) {
  const { creation, review, content, locked, gearLocked, change } = props;
  const [open, setOpen] = useState<Step | null>(
    () => review.steps.find((s) => s.status !== "done" && s.status !== "optional")?.step ?? null,
  );
  const isLocked = (step: Step) => (locked && step !== "identity") || (gearLocked && step === "equipment");
  return review.steps.map((report, at) => (
    <Section
      key={report.step}
      step={report.step}
      title={`${at + 1}. ${t(STEPS[report.step])}`}
      report={report}
      open={open === report.step}
      locked={isLocked(report.step)}
      onToggle={() => setOpen(open === report.step ? null : report.step)}
      onAllow={(key, reason) =>
        change(({ accepted }) => {
          const { [key]: _, ...others } = accepted;
          return { accepted: reason === null ? others : { ...others, [key]: reason } };
        })
      }
    >
      {!locked && !isLocked(report.step) && (report.step !== "powers" || review.slots.some((slot) => slot.step === "powers")) && (
        <button
          className="random"
          aria-label={t("Choose at random: {what}", { what: t(STEPS[report.step]) })}
          onClick={() => props.onRandom(report.step)}
        >
          {t("Choose at random")}
        </button>
      )}
      <StepBody step={report.step} creation={creation} review={review} content={content} change={change} />
    </Section>
  ));
}
