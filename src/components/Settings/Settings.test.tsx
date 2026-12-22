import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import Settings from './Settings';

// Mock API layer used by the settings screens
const mockUpdateProfile = vi.fn();
const mockUpdateNotifications = vi.fn();
const mockEnable2FA = vi.fn();
const mockDisable2FA = vi.fn();
const mockAddWallet = vi.fn();
const mockRemoveWallet = vi.fn();
const mockSetDefaultWallet = vi.fn();

vi.mock('../../services/settingsApi', () => ({
  updateProfile: (...args: unknown[]) => mockUpdateProfile(...args),
  updateNotificationPreferences: (...args: unknown[]) => mockUpdateNotifications(...args),
  enableTwoFactor: (...args: unknown[]) => mockEnable2FA(...args),
  disableTwoFactor: (...args: unknown[]) => mockDisable2FA(...args),
  addConnectedWallet: (...args: unknown[]) => mockAddWallet(...args),
  removeConnectedWallet: (...args: unknown[]) => mockRemoveWallet(...args),
  setDefaultWallet: (...args: unknown[]) => mockSetDefaultWallet(...args),
}));

const baseUser = {
  name: 'Jane Doe',
  email: 'jane@example.com',
  avatar: 'https://example.com/avatar.png',
  twoFactorEnabled: false,
  notificationPreferences: {
    email: true,
    push: false,
    marketing: false,
  },
  connectedWallets: [
    { id: 'w1', address: '0xabc', label: 'Main', isDefault: true },
    { id: 'w2', address: '0xdef', label: 'Savings', isDefault: false },
  ],
};

describe('Settings', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockUpdateProfile.mockResolvedValue({ success: true });
    mockUpdateNotifications.mockResolvedValue({ success: true });
    mockEnable2FA.mockResolvedValue({ success: true, secret: 'SECRET' });
    mockDisable2FA.mockResolvedValue({ success: true });
    mockAddWallet.mockResolvedValue({ success: true });
    mockRemoveWallet.mockResolvedValue({ success: true });
    mockSetDefaultWallet.mockResolvedValue({ success: true });
  });

  describe('profile updates', () => {
    it('updates name, email, and avatar', async () => {
      const user = userEvent.setup();
      render(<Settings user={baseUser} />);

      const nameInput = screen.getByLabelText(/name/i);
      const emailInput = screen.getByLabelText(/email/i);
      const avatarInput = screen.getByLabelText(/avatar/i);

      await user.clear(nameInput);
      await user.type(nameInput, 'John Smith');
      await user.clear(emailInput);
      await user.type(emailInput, 'john@example.com');
      await user.clear(avatarInput);
      await user.type(avatarInput, 'https://example.com/new.png');

      await user.click(screen.getByRole('button', { name: /save/i }));

      await waitFor(() => {
        expect(mockUpdateProfile).toHaveBeenCalledWith({
          name: 'John Smith',
          email: 'john@example.com',
          avatar: 'https://example.com/new.png',
        });
      });
    });
  });

  describe('notification preferences', () => {
    it('persists toggled preferences on save', async () => {
      const user = userEvent.setup();
      render(<Settings user={baseUser} />);

      const pushToggle = screen.getByLabelText(/push/i);
      const marketingToggle = screen.getByLabelText(/marketing/i);

      await user.click(pushToggle);
      await user.click(marketingToggle);
      await user.click(screen.getByRole('button', { name: /save/i }));

      await waitFor(() => {
        expect(mockUpdateNotifications).toHaveBeenCalledWith({
          email: true,
          push: true,
          marketing: true,
        });
      });
    });
  });

  describe('2FA flow', () => {
    it('enables two-factor authentication', async () => {
      const user = userEvent.setup();
      render(<Settings user={baseUser} />);

      await user.click(screen.getByRole('button', { name: /enable 2fa/i }));

      await waitFor(() => {
        expect(mockEnable2FA).toHaveBeenCalled();
      });
    });

    it('disables two-factor authentication', async () => {
      const user = userEvent.setup();
      render(<Settings user={{ ...baseUser, twoFactorEnabled: true }} />);

      await user.click(screen.getByRole('button', { name: /disable 2fa/i }));

      await waitFor(() => {
        expect(mockDisable2FA).toHaveBeenCalled();
      });
    });
  });

  describe('connected wallets', () => {
    it('adds a new wallet', async () => {
      const user = userEvent.setup();
      render(<Settings user={baseUser} />);

      await user.type(screen.getByLabelText(/wallet address/i), '0x123');
      await user.click(screen.getByRole('button', { name: /add wallet/i }));

      await waitFor(() => {
        expect(mockAddWallet).toHaveBeenCalledWith('0x123');
      });
    });

    it('removes a wallet', async () => {
      const user = userEvent.setup();
      render(<Settings user={baseUser} />);

      const removeButtons = screen.getAllByRole('button', { name: /remove/i });
      await user.click(removeButtons[1]);

      await waitFor(() => {
        expect(mockRemoveWallet).toHaveBeenCalledWith('w2');
      });
    });

    it('sets a wallet as default', async () => {
      const user = userEvent.setup();
      render(<Settings user={baseUser} />);

      const defaultButtons = screen.getAllByRole('button', { name: /set default/i });
      await user.click(defaultButtons[0]);

      await waitFor(() => {
        expect(mockSetDefaultWallet).toHaveBeenCalledWith('w2');
      });
    });
  });
});
