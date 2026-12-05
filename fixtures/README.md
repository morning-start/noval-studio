# fixtures

这里放**书稿数据**，不放软件文案。

- `示例小说/` 是一本完整的示例书：`noval-book.json`、立意、世界图、卷纲、事件链、章纲、正文、摘要。
- 示例书在仓库里是普通文件；应用不会自动创建或覆盖用户的任何书。
- 想把它放进默认书架：

  ```powershell
  bun run seed:sample
  ```

  已有同名书时不会覆盖；确实要重置加 `--force`。

- 测试（Rust/Vitest）只写系统临时目录，不写 `%USERPROFILE%\NovalStudio\books`。
- 软件界面文案在 `src/`；小说正文/设定/章纲只来自书架里的文件。
