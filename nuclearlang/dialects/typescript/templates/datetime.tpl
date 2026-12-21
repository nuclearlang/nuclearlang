/**
 * Nuclear's dates over `Date`. A date is read in UTC unless it is a `Dates.Local`: what `DateTime(...)`,
 * `DateTime.now()` and `toLocal()` give. Both kinds are the same instant (`getTime()`); only what the members read
 * (`year`, `hour`, `weekday`...) differs.
 */
class Dates {
  static readonly Local = class extends Date {};

  static year(d: Date): number {
    return d instanceof Dates.Local ? d.getFullYear() : d.getUTCFullYear();
  }
  static month(d: Date): number {
    return (d instanceof Dates.Local ? d.getMonth() : d.getUTCMonth()) + 1;
  }
  static day(d: Date): number {
    return d instanceof Dates.Local ? d.getDate() : d.getUTCDate();
  }
  static hour(d: Date): number {
    return d instanceof Dates.Local ? d.getHours() : d.getUTCHours();
  }
  static minute(d: Date): number {
    return d instanceof Dates.Local ? d.getMinutes() : d.getUTCMinutes();
  }
  static second(d: Date): number {
    return d instanceof Dates.Local ? d.getSeconds() : d.getUTCSeconds();
  }
  static millisecond(d: Date): number {
    return d instanceof Dates.Local ? d.getMilliseconds() : d.getUTCMilliseconds();
  }
  /** 1 (Monday) to 7 (Sunday). */
  static weekday(d: Date): number {
    return (d instanceof Dates.Local ? d.getDay() : d.getUTCDay()) || 7;
  }
  /** The date of the same kind `ms` later: what `add` and `subtract` give. */
  static add(d: Date, ms: number): Date {
    return d instanceof Dates.Local ? new Dates.Local(d.getTime() + ms) : new Date(d.getTime() + ms);
  }
  /** The date an ISO 8601 text writes, or `null`: in UTC when the text has a zone, in local time when it has none. */
  static parse(text: string): Date | null {
    const m = /^(\d{4})-(\d\d)-(\d\d)(?:[T ](\d\d):(\d\d)(?::(\d\d)(?:\.(\d+))?)?(Z|[+-]\d\d:?\d\d)?)?$/.exec(text);
    if (!m) return null;
    const [year, month, day, hour, minute, second] = m.slice(1, 7).map((part) => Number(part ?? 0));
    const ms = Number((m[7] ?? '').slice(0, 3).padEnd(3, '0'));
    if (hour > 23 || minute > 59 || second > 59) return null;
    const zone = m[8];
    // a day the month does not have rolls over into the next month: it is not a date
    if (zone === undefined) {
      const local = new Dates.Local(0);
      local.setFullYear(year, month - 1, day);
      local.setHours(hour, minute, second, ms);
      return local.getMonth() === month - 1 && local.getDate() === day ? local : null;
    }
    const utc = new Date(0);
    utc.setUTCFullYear(year, month - 1, day);
    utc.setUTCHours(hour, minute, second, ms);
    if (utc.getUTCMonth() !== month - 1 || utc.getUTCDate() !== day) return null;
    if (zone === 'Z') return utc;
    const offset = (Number(zone.slice(1, 3)) * 60 + Number(zone.slice(-2))) * 60000;
    return new Date(utc.getTime() + (zone[0] === '-' ? offset : -offset));
  }
}
