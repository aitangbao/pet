/** 后端沿用距 2001-01-01 UTC 的秒数，展示时转换为浏览器本地时间。 */
export const APPLE_EPOCH_OFFSET_SECONDS = 978_307_200;

const timeFormatter = new Intl.DateTimeFormat('zh-CN', {
  hour: '2-digit',
  minute: '2-digit',
  hour12: false,
});

export function messageDate(createdAt) {
  return new Date((createdAt + APPLE_EPOCH_OFFSET_SECONDS) * 1000);
}

function sameDay(left, right) {
  return left.getFullYear() === right.getFullYear()
    && left.getMonth() === right.getMonth()
    && left.getDate() === right.getDate();
}

/** 只显示到分钟；跨年消息显示日期，避免把旧消息误当成今天的对话。 */
export function messageTime(createdAt, now = new Date()) {
  const date = messageDate(createdAt);
  if (Number.isNaN(date.getTime())) return '';
  const time = timeFormatter.format(date);
  if (sameDay(date, now)) return `今天 ${time}`;
  if (date.getFullYear() === now.getFullYear()) {
    return `${date.getMonth() + 1}月${date.getDate()}日 ${time}`;
  }
  return `${date.getFullYear()}年${date.getMonth() + 1}月${date.getDate()}日`;
}

/** <time datetime> 使用本地时区的 ISO 值。 */
export function messageDateTime(createdAt) {
  const date = messageDate(createdAt);
  return Number.isNaN(date.getTime()) ? '' : date.toISOString();
}
