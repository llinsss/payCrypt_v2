# Backend Testing

## Running the test suite (CI-safe)

All Monnify and Paystack integration tests use [`nock`](https://github.com/nock/nock)
to intercept HTTP requests. No real network calls are made, so the suite runs
in CI without provider credentials.

```bash
cd backend
npm test
```

To run only the provider integration tests:

```bash
npx jest tests/monnify.paystack.integration.test.js
```

## Running against the real sandbox

The mocked tests are the default. To exercise the real Monnify/Paystack sandbox
APIs locally, set the sandbox credentials and disable the nock interceptors:

```bash
export MONNIFY_API_KEY=your_sandbox_key
export MONNIFY_SECRET_KEY=your_sandbox_secret
export MONNIFY_CONTRACT_CODE=your_contract_code
export PAYSTACK_SECRET_KEY=sk_test_xxxxxxxxxxxxxxxx

# Opt out of nock interception for a live sandbox run
export ALLOW_LIVE_PROVIDER_CALLS=true

npx jest tests/monnify.paystack.integration.test.js
```

> **Note:** Never commit sandbox or live keys. Live sandbox runs are for local
debugging only and should not be enabled in CI.
