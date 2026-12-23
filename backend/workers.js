import { balanceWorker } from "./workers/balance.js";
import {
  executionWorker,
  notificationWorker,
  schedulerQueue,
  notifierQueue,
} from "./workers/scheduler.js";
import { transactionConfirmationWorker } from "./workers/transactionConfirmation.js";
import batchPaymentWorker from "./workers/batchPayment.js";
import {
  escrowRefundQueue,
  escrowRefundWorker,
  registerEscrowRefundJob,
} from "./workers/escrowRefund.js";
import { paymentArchivalWorker } from "./workers/paymentArchival.js";
import { paymentArchivalQueue } from "./queues/paymentArchival.js";
import { exportQueue, exportWorker } from "./queues/exportQueue.js";
import UssdService from "./services/UssdService.js";

const workers = [
  balanceWorker,
  executionWorker,
  notificationWorker,
  transactionConfirmationWorker,
  batchPaymentWorker,
  exportWorker,
  escrowRefundWorker,
  paymentArchivalWorker,
].filter(Boolean);

const queues = [
  schedulerQueue,
  notifierQueue,
  exportQueue,
  escrowRefundQueue,
  paymentArchivalQueue,
].filter(Boolean);

export const shutdownWorkers = async (timeoutMs = 10000) => {
  if (!workers.length && !queues.length) return;

  const timeout = new Promise((_, reject) => {
    const timer = setTimeout(
      () => reject(new Error(`Worker shutdown exceeded ${timeoutMs}ms`)),
      timeoutMs
    );
    timer.unref();
  });

  await Promise.race([
    (async () => {
      await Promise.all(workers.map((worker) => worker.pause(true)));
      await Promise.all(workers.map((worker) => worker.close()));
      await Promise.all(queues.map((queue) => queue.close()));
    })(),
    timeout,
  ]);
};

registerEscrowRefundJob().catch((err) => {
  console.error("Failed to register the escrow refund job:", err.message);
});

/**
 * Housekeeping schedule
 *
 * Cleanup tasks registered here run on a fixed interval. Each task is
 * isolated so a failure in one task does not prevent the others from
 * running, and the number of records cleaned is logged at INFO level.
 *
 * - Expired USSD sessions: every 5 minutes (UssdService.cleanupExpiredSessions)
 */
const HOUSEKEEPING_TASKS = [
  {
    name: "expiredUssdSessions",
    intervalMs: 5 * 60 * 1000,
    run: () => UssdService.cleanupExpiredSessions(),
  },
];

export const runHousekeeping = async () => {
  for (const task of HOUSEKEEPING_TASKS) {
    try {
      const cleaned = await task.run();
      const count = typeof cleaned === "number" ? cleaned : 0;
      console.info(
        `[housekeeping] ${task.name}: cleaned ${count} record(s)`
      );
    } catch (error) {
      console.error(
        `[housekeeping] ${task.name} failed: ${error?.message || error}`
      );
    }
  }
};

// Run housekeeping tasks on their configured schedules
for (const task of HOUSEKEEPING_TASKS) {
  setInterval(() => {
    runHousekeeping();
  }, task.intervalMs);
}
