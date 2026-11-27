// [before the name, after the name]. Without a name the two halves just join: "Still up?"
const phrases = {
  "late-night": [["Still up", "?"], ["Can't sleep", "?"], ["Night owl hours", ""], ["One more song", "?"]],
  "early-morning": [["Early start", ""], ["Rise and shine", ""], ["Up with the sun", ""], ["Morning already", "?"]],
  morning: [["Morning", ""], ["Fresh start", ""], ["Let's get going", ""], ["Hey", ""]],
  afternoon: [["Afternoon", ""], ["Back at it", ""], ["Music break", "?"], ["Keep it moving", ""]],
  evening: [["Evening", ""], ["Winding down", "?"], ["Golden hour", ""], ["Long day", "?"]],
  night: [["Lights low", ""], ["Quiet hours", ""], ["Late one", "?"], ["Easy night", ""]],
} satisfies Record<string, [string, string][]>;

type Bucket = keyof typeof phrases;
const choices = new Map<Bucket, number>();

export function timeBucket(date = new Date()): Bucket {
  const hour = date.getHours();
  if (hour < 5) return "late-night";
  if (hour < 9) return "early-morning";
  if (hour < 12) return "morning";
  if (hour < 17) return "afternoon";
  if (hour < 21) return "evening";
  return "night";
}

/** The greeting split around the name, so the name can be styled on its own. */
export function greeting(name: string | null, date = new Date()): { pre: string; name: string; post: string } {
  const bucket = timeBucket(date);
  const options = phrases[bucket];
  let choice = choices.get(bucket);
  if (choice === undefined) {
    choice = Math.floor(Math.random() * options.length);
    choices.set(bucket, choice);
  }
  const [pre, post] = options[choice];
  const n = name?.trim() ?? "";
  return n ? { pre: `${pre}, `, name: n, post } : { pre, name: "", post };
}
