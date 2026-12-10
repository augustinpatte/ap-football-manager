import type { InteractionKind, TopicOffer } from "../../services/interactionService";

/** The translation key of a talk topic's situation line. */
export function topicKey(kind: InteractionKind, topic: string): string {
  return `interaction.topic.${kind}.${topic}`;
}

/** The translation key of what the manager says, for a talk. */
export function optionKey(kind: InteractionKind, topic: string, option: string): string {
  return `interaction.option.${kind}.${topic}.${option}`;
}

/** Whether the occasion is a press conference, whose topics are questions. */
export function isPress(kind: InteractionKind): boolean {
  return kind === "preMatchPress" || kind === "postMatchPress";
}

/** The key of a question a reporter asks. After a match the game's own texts are reused. */
export function questionKey(kind: InteractionKind, topic: TopicOffer): string {
  if (kind === "preMatchPress") {
    return topic.id === "opponent"
      ? "interaction.question.opponent"
      : `interaction.question.${topic.id}.${topic.variant}`;
  }
  switch (topic.id) {
    case "result":
      return `match.press.result.questions.${topic.variant}`;
    case "player_focus":
      return `match.press.playerFocus.questions.${topic.variant}`;
    case "tactics":
      return "match.press.tactics.question";
    case "fans":
      return `match.press.fans.questions.${topic.variant}`;
    default:
      return "match.press.ahead.question";
  }
}

/** The key of an answer's wording; the same keys the news article quotes. */
export function answerKey(kind: InteractionKind, topic: TopicOffer, option: string): string {
  if (kind === "preMatchPress") return `interaction.answer.${topic.id}.${option}`;
  switch (topic.id) {
    case "result":
      return `match.press.result.responses.${topic.variant}.${option}.text`;
    case "player_focus":
      return `match.press.playerFocus.responses.${option}.text`;
    case "tactics":
      return `match.press.tactics.responses.${option}.text`;
    case "fans":
      return `match.press.fans.responses.${topic.variant}.${option}.text`;
    default:
      return `match.press.ahead.responses.${option}.text`;
  }
}
