/** 请求序号门控：新请求或关闭弹窗后，旧请求的成功与失败结果都不得再更新界面。 */
export function createRequestGate() {
  let generation = 0;
  return {
    begin() { return ++generation; },
    isCurrent(ticket) { return ticket === generation; },
    cancel() { generation++; },
  };
}
