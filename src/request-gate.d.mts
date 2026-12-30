/** 异步请求序号与当前弹窗生命周期绑定，不负责取消已经发出的后端调用。 */
export function createRequestGate(): {
  begin(): number;
  isCurrent(ticket: number): boolean;
  cancel(): void;
};
