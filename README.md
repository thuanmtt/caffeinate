# Caffeinate

Công tắc trên thanh menu macOS cho `caffeinate`, viết bằng Rust.
*A macOS menu bar switch for `caffeinate`, written in Rust. English below.*

## Tiếng Việt

Cốc trên thanh menu đầy khi **bất kỳ** tiến trình `caffeinate` nào của máy đang chạy,
kể cả cái bạn gõ trong Terminal hay tmux, không chỉ cái do app bật. App đọc trạng thái
từ danh sách tiến trình thật mỗi giây, nên không bao giờ báo sai.

- **Bấm trái**: bật giữ máy thức. Nếu đang bật thì dừng mọi `caffeinate` của bạn.
- **Bấm phải** (hoặc Control + bấm): mở menu với danh sách tiến trình đang chạy
  (bấm một dòng để dừng riêng nó), chọn loại giấc ngủ cần ngăn, hẹn giờ tự tắt,
  mở cùng máy.
- **Cửa sổ** (*Mở cửa sổ Caffeinate…*): các nút giống menu, mỗi tiến trình có nút *Dừng*.
- `caffeinate` của tài khoản khác vẫn hiện nhưng không dừng được (cần quyền quản trị).
- Giao diện tiếng Việt hoặc tiếng Anh: mặc định theo ngôn ngữ của macOS, đổi được ở mục *Ngôn ngữ* trong menu hoặc cửa sổ.

### Cài đặt

```sh
brew install --cask thuanmtt/tap/caffeinate
```

Cần macOS 13 Ventura trở lên. App chỉ được ký ad-hoc (chưa notarize); cask tự gỡ cờ
quarantine sau khi cài nên mở được ngay.

### Tự build

```sh
cargo test
./scripts/bundle.sh          # ra dist/Caffeinate.app và dist/Caffeinate-<version>.zip
```

`bundle.sh` cần hai target `aarch64-apple-darwin` và `x86_64-apple-darwin`
(`rustup target add …`) để build bản universal.

### Phát hành bản mới

1. Tăng `version` trong `Cargo.toml`, commit.
2. `git tag v<version> && git push origin v<version>`.
3. Workflow *Release* build app, tạo GitHub Release, và đính kèm `caffeinate.rb` đã điền
   sẵn version + sha256. Chép file đó vào `Casks/caffeinate.rb` của repo `homebrew-tap`.

## English

The cup in the menu bar is full whenever **any** `caffeinate` process is running on your
Mac, including one you started in Terminal or tmux, not just the one the app started.
The app reads the real process list every second, so it never shows a stale state.

- **Left-click**: keep your Mac awake. If it already is, stop all of your `caffeinate` processes.
- **Right-click** (or Control-click): open the menu. It lists running processes (click one
  to stop just that one), the kinds of sleep to prevent, an auto-off timer, and open at login.
- **Window** (*Open Caffeinate window…*): the same controls, with a *Stop* button per process.
- Another account's `caffeinate` is shown but can't be stopped (needs admin rights).
- Vietnamese or English interface: follows your macOS language by default; change it under *Language* in the menu or window.

### Install

```sh
brew install --cask thuanmtt/tap/caffeinate
```

Requires macOS 13 Ventura or later. The app is signed ad hoc, not notarised; the cask
removes the quarantine flag after install so it opens right away.

### Build it yourself

```sh
cargo test
./scripts/bundle.sh          # makes dist/Caffeinate.app and dist/Caffeinate-<version>.zip
```

### Release

Bump `version` in `Cargo.toml`, then push a `v<version>` tag. The *Release* workflow
builds the app, creates the GitHub Release, and attaches a ready `caffeinate.rb`; copy it
to `Casks/caffeinate.rb` in the `homebrew-tap` repo.

## License

MIT
