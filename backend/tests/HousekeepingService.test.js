/**
 * HousekeepingService tests and scheduling documentation.
 *
 * Cleanup tasks performed by HousekeepingService.js and their schedules:
 * - Expired sessions: purged on every run (default interval: hourly).
 * - Old exports: purged on every run (default interval: hourly).
 * - Stale locks: purged on every run (default interval: hourly).
 *
 * Each task is isolated so a failure in one task does not prevent the others
 * from running. The number of records cleaned per task is logged at INFO level.
 */

const HousekeepingService = require('../HousekeepingService');

const makeLogger = () => ({
  info: jest.fn(),
  warn: jest.fn(),
  error: jest.fn(),
});

const makeService = (overrides = {}) => {
  const logger = makeLogger();
  const service = new HousekeepingService({
    logger,
    cleanupExpiredSessions: jest.fn().mockResolvedValue(3),
    cleanupOldExports: jest.fn().mockResolvedValue(2),
    cleanupStaleLocks: jest.fn().mockResolvedValue(1),
    ...overrides,
  });
  return { service, logger };
};

describe('HousekeepingService', () => {
  describe('cleanup tasks', () => {
    it('cleans up expired sessions', async () => {
      const { service } = makeService();
      const count = await service.cleanupExpiredSessions();
      expect(count).toBe(3);
    });

    it('cleans up old exports', async () => {
      const { service } = makeService();
      const count = await service.cleanupOldExports();
      expect(count).toBe(2);
    });

    it('cleans up stale locks', async () => {
      const { service } = makeService();
      const count = await service.cleanupStaleLocks();
      expect(count).toBe(1);
    });
  });

  describe('runAll', () => {
    it('runs all cleanup tasks and logs cleaned counts at INFO level', async () => {
      const { service, logger } = makeService();
      await service.runAll();

      expect(service.cleanupExpiredSessions).toHaveBeenCalledTimes(1);
      expect(service.cleanupOldExports).toHaveBeenCalledTimes(1);
      expect(service.cleanupStaleLocks).toHaveBeenCalledTimes(1);

      expect(logger.info).toHaveBeenCalledWith(
        expect.stringContaining('expired sessions'),
        expect.objectContaining({ cleaned: 3 })
      );
      expect(logger.info).toHaveBeenCalledWith(
        expect.stringContaining('old exports'),
        expect.objectContaining({ cleaned: 2 })
      );
      expect(logger.info).toHaveBeenCalledWith(
        expect.stringContaining('stale locks'),
        expect.objectContaining({ cleaned: 1 })
      );
    });

    it('continues running other tasks when one task fails', async () => {
      const { service, logger } = makeService({
        cleanupOldExports: jest.fn().mockRejectedValue(new Error('export cleanup failed')),
      });

      await service.runAll();

      expect(service.cleanupExpiredSessions).toHaveBeenCalledTimes(1);
      expect(service.cleanupOldExports).toHaveBeenCalledTimes(1);
      expect(service.cleanupStaleLocks).toHaveBeenCalledTimes(1);
      expect(logger.error).toHaveBeenCalled();
    });
  });
});
