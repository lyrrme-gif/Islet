// catalog.ts: every desktop widget there is: [setting id, kind, name, what it shows, on at first].
export const CATALOG: [string, string, string, string, "on" | "off"][] = [
  ["deskTime", "time", "Glass time", "Date over tall glass digits", "on"],
  ["deskStack", "stack", "Glass hour", "Hours over minutes, very tall", "off"],
  ["deskCalendar", "calendar", "Calendar", "This month", "on"],
  ["deskDate", "date", "Date", "Today's number, big", "off"],
  ["deskWeek", "week", "Week", "This week in a strip", "off"],
  ["deskOrb", "orb", "Round clock", "Hands on a glass disc", "off"],
  ["deskClock", "clock", "Classic clock", "Roman numbers or digits", "on"],
  ["deskMusic", "music", "Music", "Cover, progress and buttons", "on"],
  ["deskSystem", "system", "System", "Processor, memory and disk rings", "on"],
  ["deskWeather", "weather", "Weather", "Temperature and sky now", "off"],
  ["deskBattery", "battery", "Battery", "Charge and time left", "off"],
  ["deskTodo", "todo", "To-do", "Your island to-do list", "off"],
  ["deskNotes", "notes", "Sticky note", "Type a note that stays", "off"],
  ["deskProgress", "progress", "Progress", "How far the day, week and year are", "off"],
  ["deskFocus", "focus", "Focus timer", "25 minutes of focus", "off"],
];
