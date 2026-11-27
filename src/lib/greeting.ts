const phrases = {
  "late-night": [
    "Burning the midnight oil{name}?",
    "Still up{name}?",
    "One more song{name}?",
    "Keeping the night company{name}?",
    "A soundtrack for the small hours{name}",
    "Up late with the music{name}",
  ],
  "early-morning": [
    "Early start{name}",
    "Up with the sun{name}?",
    "Rise and play{name}",
    "First song of the day{name}?",
    "Ease into the day{name}",
    "Starting fresh{name}",
  ],
  morning: [
    "Morning{name}",
    "What's on today{name}?",
    "Find your morning rhythm{name}",
    "Ready to press play{name}?",
    "A little music to start{name}?",
    "Good to see you{name}",
  ],
  afternoon: [
    "Afternoon{name}",
    "Back at it{name}",
    "Time for a music break{name}?",
    "Keep the day moving{name}",
    "What's the mood{name}?",
    "Find your next favorite{name}",
  ],
  evening: [
    "Evening{name}",
    "Winding down{name}?",
    "Set the evening mood{name}",
    "How was your day{name}?",
    "Something mellow{name}?",
    "Your evening soundtrack awaits{name}",
  ],
  night: [
    "Night owl mode{name}",
    "A little night music{name}?",
    "Take it easy{name}",
    "Closing out the day{name}?",
    "What's playing tonight{name}?",
    "Time to unwind{name}",
  ],
};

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

function format(phrase: string, name: string | null): string {
  const trimmed = name?.trim();
  return phrase.replace("{name}", trimmed ? `, ${trimmed}` : "");
}

export function greeting(name: string | null, date = new Date()): string {
  const bucket = timeBucket(date);
  const options = phrases[bucket];
  let choice = choices.get(bucket);
  if (choice === undefined) {
    choice = Math.floor(Math.random() * options.length);
    choices.set(bucket, choice);
  }
  return format(options[choice], name);
}

export function __selfTest(): void {
  for (const options of Object.values(phrases)) {
    if (!options.length) throw new Error("Missing greeting phrases");
    for (const phrase of options) {
      const anonymous = format(phrase, null);
      if (/undefined|,\s*(?:[?!]|$)|\{name\}/.test(anonymous)) {
        throw new Error(`Invalid anonymous greeting: ${anonymous}`);
      }
    }
  }
}

if (import.meta.env.DEV) __selfTest();
