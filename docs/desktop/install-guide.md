# Installing LexPH on your Mac

LexPH is a Philippine legal research assistant for Apple Silicon Macs (M1 or newer) running macOS 14
or later. It searches Philippine laws and Supreme Court decisions on your Mac, reads the PDFs you
upload, and answers with citations. It uses Claude, so you need your own Claude plan (step 3).

## 1. Get the app

1. You will receive one file, `LexPH-<version>-arm64.dmg` (about 1.4 GB), by AirDrop or a shared
   link.
2. Double-click the `.dmg`. A window opens with the LexPH icon.
3. Drag **LexPH** onto the **Applications** folder in that window.
4. Eject the disk image (the eject button next to "LexPH" in Finder's sidebar). You can then delete
   the `.dmg` file.

## 2. Open it the first time

LexPH is not from the App Store and is not notarised by Apple, so macOS blocks the first open. You
only need to do this once.

1. Open **Applications** and double-click **LexPH**.
2. macOS shows "LexPH" Not Opened. Click **Done**. (Do not click Move to Trash.)
3. Open **System Settings → Privacy & Security**. Scroll down to the Security section.
4. Next to the message that LexPH was blocked, click **Open Anyway**. Confirm with your password or
   Touch ID, then click **Open Anyway** again if asked.

If **Open Anyway** does not appear, paste this line in Terminal and press Return, then open LexPH
again:

```
xattr -dr com.apple.quarantine /Applications/LexPH.app
```

## 3. Connect your Claude plan

LexPH answers through **Claude Code**, Anthropic's own program, signed in with your own Claude plan.
There is no API key and LexPH never sees your password. You need a Claude plan that includes Claude
Code (Pro or Max). You only do this once.

1. Open **Terminal** (in Applications → Utilities).
2. Paste this line and press Return. It installs Claude Code from Anthropic:

   ```
   curl -fsSL https://claude.ai/install.sh | bash
   ```

3. Type `claude`, press Return, and sign in with your Claude account when it asks. Then close
   Terminal.
4. In LexPH, open **Settings → Claude connection** and click **Check again**. It shows **Ready**.

- Use your own Claude account. Do not share one account between people.
- Questions count against your normal Claude limits, together with your other Claude use. When the
  limit is reached, LexPH says when it resets and you can use **Search only** until then.
- If you turned on paid extra usage in your Claude account, going over the limit can cost money. You
  can turn it off in Claude's settings.
- **Settings → Daily question limit** (100 by default) is an extra brake.
- You can skip this step: **Search only** needs no Claude at all.

## 4. Your documents and chats

- Everything you upload and every chat is stored only on this Mac, in
  `~/Library/Application Support/ph.lexph.desktop/`
  (Finder: **Go → Go to Folder…**, paste that path, press Return).
- **Back up:** quit LexPH, then copy that whole folder somewhere safe. To restore, quit LexPH and
  copy it back.
- Deleting LexPH from Applications does not delete that folder.

## 5. Things to know

- **Your question, the recent messages in that chat and the passages found are sent to Anthropic**
  through your own Claude Code. Claude Code also adds your account email, macOS version, working
  folder and the date. PDFs stay on your Mac; only the pages a question needs are sent.
- **Scanned PDFs cannot be read yet.** LexPH reads PDFs that contain real text.
- **LexPH is a research aid, not legal advice.** Answers can be wrong. Check every important
  citation against the official source (SC E-Library, Official Gazette, Lawphil) before you rely on
  it.
- **Coverage:** the bundled laws and decisions come from public datasets and may be incomplete or
  not the latest amended text. Laws are shown as enacted.
- **Decisions** show party names exactly as the Supreme Court published them.
- **Data credit:** statute and decision data from
  [OmniCorpus](https://huggingface.co/datasets/mongramosjr/philippine-omnicorpus) (ODC-By), with
  credit to its author. Philippine government works carry no copyright (RA 8293, Sec. 176).

## Owner test checklist (run on the final DMG before sharing it)

Run these on a fresh macOS user account, in order. Each must pass.

1. Install the DMG (sections 1 and 2, including Open Anyway).
2. After the loading screen, **Settings** opens by itself and shows that Claude is not connected.
3. Before connecting, ask a question with Search only: matching laws and decisions appear.
4. Do section 3, then **Check again**: the connection shows Ready.
5. Ask a question that needs a statute; the answer cites the law.
6. Upload a PDF, ask about it, and open the PDF citation at its page.
7. Run `claude auth logout` in Terminal, then **Check again**: LexPH shows Not signed in and offers
   Search only. Sign in again with `claude`.
8. Quit and reopen; chats and files are still there.
