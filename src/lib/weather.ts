// Weather from Open-Meteo. No key, no account, and the only thing sent is the
// coordinates of the place picked in settings. Nothing is asked for until a place is set.

import { language } from "./i18n";
import { isoDate } from "./format";
import type { IconName } from "./Icon.svelte";
import type { Place } from "./types";

export interface Forecast {
  place: string;
  fahrenheit: boolean;
  temperature: number;
  feels: number;
  code: number;
  day: boolean;
  wind: number;
  humidity: number;
  days: { date: string; code: number; high: number; low: number }[];
}

const native = "__TAURI_INTERNALS__" in window;

interface Sky {
  label: string;
  icon: IconName;
}

// WMO weather interpretation codes, the way Open-Meteo reports them
const skies: [number[], Sky][] = [
  [[0], { label: "Clear sky", icon: "sun" }],
  [[1, 2], { label: "Partly cloudy", icon: "partly" }],
  [[3], { label: "Overcast", icon: "cloud" }],
  [[45, 48], { label: "Fog", icon: "fog" }],
  [[51, 53, 55, 56, 57], { label: "Drizzle", icon: "rain" }],
  [[61, 63, 65, 66, 67, 80, 81, 82], { label: "Rain", icon: "rain" }],
  [[71, 73, 75, 77, 85, 86], { label: "Snow", icon: "snow" }],
  [[95, 96, 99], { label: "Thunderstorm", icon: "storm" }],
];

export function sky(code: number, day = true): Sky {
  const found = skies.find(([codes]) => codes.includes(code))?.[1] ?? { label: "Cloudy", icon: "cloud" as IconName };
  if (!day && found.icon === "sun") return { label: found.label, icon: "moon" };
  return found;
}

async function ask<T>(url: string): Promise<T> {
  const response = await fetch(url, { signal: AbortSignal.timeout(12000) });
  if (!response.ok) throw new Error(`weather service answered ${response.status}`);
  return (await response.json()) as T;
}

const samplePlaces: Place[] = [
  { name: "Lisbon", region: "Portugal", latitude: 38.72, longitude: -9.14 },
  { name: "Kyoto", region: "Japan", latitude: 35.01, longitude: 135.77 },
];

export async function findPlaces(query: string): Promise<Place[]> {
  const name = query.trim();
  if (name.length < 2) return [];
  if (!native) return samplePlaces.filter((place) => place.name.toLowerCase().startsWith(name.toLowerCase()));

  interface Hit {
    name: string;
    admin1?: string;
    country?: string;
    latitude: number;
    longitude: number;
  }
  // place names come back in the language of the interface where the service has them
  const url =
    `https://geocoding-api.open-meteo.com/v1/search?count=6&format=json&language=${language().id}` +
    `&name=${encodeURIComponent(name)}`;
  const found = await ask<{ results?: Hit[] }>(url);
  return (found.results ?? []).map((hit) => ({
    name: hit.name,
    region: [hit.admin1, hit.country].filter((part) => part && part !== hit.name).join(", "),
    // three decimals is a few hundred metres, plenty for weather
    latitude: Math.round(hit.latitude * 1000) / 1000,
    longitude: Math.round(hit.longitude * 1000) / 1000,
  }));
}

function sample(place: Place, fahrenheit: boolean): Forecast {
  const warm = (celsius: number) => Math.round(fahrenheit ? celsius * 1.8 + 32 : celsius);
  const start = new Date();
  const codes = [2, 61, 3, 0, 71];
  return {
    place: place.name,
    fahrenheit,
    temperature: warm(18),
    feels: warm(17),
    code: 2,
    day: true,
    wind: 11,
    humidity: 62,
    days: codes.map((code, i) => {
      const date = new Date(start.getFullYear(), start.getMonth(), start.getDate() + i);
      return { date: isoDate(date), code, high: warm(19 - i), low: warm(11 - i) };
    }),
  };
}

export async function loadForecast(place: Place, fahrenheit: boolean): Promise<Forecast> {
  if (!native) return sample(place, fahrenheit);

  interface Answer {
    current: {
      temperature_2m: number;
      apparent_temperature: number;
      weather_code: number;
      is_day: number;
      wind_speed_10m: number;
      relative_humidity_2m: number;
    };
    daily: { time: string[]; weather_code: number[]; temperature_2m_max: number[]; temperature_2m_min: number[] };
  }
  const url =
    "https://api.open-meteo.com/v1/forecast" +
    `?latitude=${place.latitude}&longitude=${place.longitude}` +
    "&current=temperature_2m,apparent_temperature,weather_code,is_day,wind_speed_10m,relative_humidity_2m" +
    "&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=5&timezone=auto" +
    (fahrenheit ? "&temperature_unit=fahrenheit&wind_speed_unit=mph" : "");
  const answer = await ask<Answer>(url);
  return {
    place: place.name,
    fahrenheit,
    temperature: Math.round(answer.current.temperature_2m),
    feels: Math.round(answer.current.apparent_temperature),
    code: answer.current.weather_code,
    day: answer.current.is_day === 1,
    wind: Math.round(answer.current.wind_speed_10m),
    humidity: Math.round(answer.current.relative_humidity_2m),
    days: answer.daily.time.map((date, i) => ({
      date,
      code: answer.daily.weather_code[i],
      high: Math.round(answer.daily.temperature_2m_max[i]),
      low: Math.round(answer.daily.temperature_2m_min[i]),
    })),
  };
}
