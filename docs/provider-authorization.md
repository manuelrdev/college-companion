# Provider selection and browser authorization

## Plan-only policy for this personal build

The owner requires existing subscription allowances with no additional charges. The native service blocks API-key connections and Google Cloud OAuth inference in production, including saved assignments and the final request dispatcher. The provider hub disables those connection paths. Isolated loopback protocol fixtures remain available in debug testing only.

ChatGPT plan authorization and GitHub Copilot remain available. Before each Copilot turn, the app checks account quota and refuses requests if paid overages are allowed, quota is exhausted, or included allowance cannot be verified. Keep the provider's additional-spending budget at $0 as the server-side limit. No provider fallback, Cloud billing activation, credit purchase, or budget increase is performed.

The Google connection described below is an API connection, not a Google AI subscription connection, and is disabled under this policy. **Open Gemini** opens Google's own app so the owner can use their plan there. The Google project created for registration has no billing enabled and Gemini API activation was not submitted.

**Models & providers → Add provider** opens a searchable list of the implemented OpenAI, Anthropic, and Google Gemini API adapters. API-key connections stay separate from account/subscription connections; one does not overwrite the other.

The account section offers **Connect** for ChatGPT, GitHub Copilot, and Google Gemini. The app opens the system browser for the provider's authorization. It shows pending status and a cancellation button. Tokens stay in macOS Keychain, while settings contain only connection references, verified display identity, model availability, and non-secret client registration data. Failed/canceled authorization preserves existing connections. Authorize only in the provider's browser page; do not paste tokens into chat or application source.

## ChatGPT

The supported Sign in with ChatGPT flow registers this locally run personal app during its first sign-in. It needs no API key or client secret. The host ID persists per installation, and later sign-ins reuse the issued client registration. The app requests identity, refresh permission, and eligible ChatGPT plan usage. It validates the callback, PKCE exchange, ID-token signature/issuer/audience/nonce, stable account identity, and granted plan scope before saving a connection.

ChatGPT inference uses the public Responses API with `store: false`, `stream: true`, and no unsupported API-only output limit field. The account's displayable model list determines available catalog matches. Replies identify plan usage and link to ChatGPT usage settings; they do not present API-price estimates as subscription charges. [Official local-app integration](https://developers.openai.com/siwc/token-sharing-open-source) and [request restrictions](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations).

## Google Gemini

Google requires a registered Desktop OAuth client and a Cloud project with the Generative Language API enabled:

1. Open Google Cloud from the app's Google authorization setup panel and choose/create the intended project.
2. Enable the Generative Language API. Configure OAuth branding for **College Companion**, choose the appropriate audience, and add your Google account as a test user when using an external testing app.
3. Create an OAuth client of type **Desktop app** and download its JSON credentials.
4. In College Companion, choose **Import JSON & connect**, select that file with the native picker, and complete browser authorization.

The client secret is copied into Keychain; it does not appear in app settings or IPC. Google tokens are verified and refreshed, and requests send the bearer token plus the registered Cloud project as quota project. This is Gemini API access: a Google One subscription does not automatically become an API allowance. Provider quota/billing rules still apply. [Official OAuth setup](https://ai.google.dev/gemini-api/docs/oauth).

## GitHub Copilot

Release builds can ship a default Client ID: the workflow passes the repository variable `COLLEGE_COMPANION_GITHUB_CLIENT_ID` into the build, where `option_env!` bakes it in. A Client ID is public, not a secret. A Client ID saved in the setup panel (`oauth-registration.json`) overrides the built-in one on that computer. Pasted values are trimmed and surrounding quotes removed in both the UI and Rust. Device Flow requests send a `CollegeCompanion/<version>` User-Agent, and GitHub's error codes are shown as specific messages: `device_flow_disabled` (turn on Enable Device Flow), `incorrect_client_credentials` or a 404 (wrong Client ID), `unauthorized_client` (not a Device Flow OAuth App), and `expired_token` (start again). Those setup errors reopen the Client ID panel.

To use your own OAuth App instead:

1. Register an OAuth app in your GitHub developer settings named **College Companion**.
2. Use `https://github.com/manuelrdev/college-companion` as its homepage and `http://127.0.0.1:1455/auth/callback` as its callback URL.
3. Enable **Device flow** in the app settings and keep **Expire user access tokens** enabled. Copy the public Client ID; a client secret is not required for device authorization. Expiring tokens refresh through GitHub with rotating credentials in Keychain; legacy non-expiring device grants are also accepted.
4. Save that ID in College Companion's Copilot setup panel and choose **Save & connect**.
5. Enter the displayed one-time code on GitHub's device page and authorize the app. A Copilot entitlement and any organization approval are still required.

The official, version-pinned Copilot SDK supplies account-specific models and inference. It runs as a separate process in **Empty** mode, with ambient authentication disabled, an empty temporary working/config directory, no tools, denied permissions, no configuration discovery, and an allowlist containing only the selected model. Auto model entries are excluded. Reasoning efforts and image capability come from account model metadata. Interrupted streams preserve received text and cannot fall back to another model. Subscription usage has no invented dollar price. [GitHub authentication guidance](https://docs.github.com/en/copilot/how-tos/copilot-sdk/auth/authenticate).

## Disconnect and recovery

The app clears the selected local credential and its model assignments when disconnected. ChatGPT disconnect attempts remote refresh-session revocation before local removal. Use **Manage usage/Manage** to inspect or revoke provider authorization. If an expired credential cannot refresh, reconnect that account; the app preserves the conversation instead of substituting another provider. Local provider registration files and account model caches live in app support, outside learner vaults and the source repository.
