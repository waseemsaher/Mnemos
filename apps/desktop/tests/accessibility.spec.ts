import AxeBuilder from "@axe-core/playwright"
import { test, expect, createVault, createProject, importText } from "./fixture"

test("keyboard and contrast checks across both reading directions and theme variants", async ({
  app,
}) => {
  test.setTimeout(120_000)
  const inspect = async () => {
    const { violations } = await new AxeBuilder({ page: app })
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
      .analyze()
    expect
      .soft(
        violations.map(({ id, nodes }) => [
          id,
          nodes.map((node) => ({ target: node.target, detail: node.failureSummary })),
        ]),
      )
      .toEqual([])
    const overflow = await app.evaluate(
      () =>
        document.body.scrollWidth > window.innerWidth ||
        Array.from(document.querySelectorAll("main,dialog[open]")).some(
          (el) => el.scrollWidth > el.clientWidth + 1,
        ),
    )
    expect.soft(overflow).toBe(false)
  }
  await expect(app.getByRole("heading", { name: "Create your vault" })).toBeVisible()
  await inspect()
  await createVault(app)
  await inspect()
  await createProject(app, "مشروع Atlas")
  await importText(app, "اختبار mixed title", "SQLite متاح بلا إنترنت.")
  await inspect()
  await app.keyboard.press("/")
  await app.getByLabel("Search vault").fill("إنترنت")
  await expect(app.getByText("اختبار mixed title")).toBeVisible()
  await inspect()
  await app.keyboard.press("Control+k")
  await expect(app.getByRole("dialog")).toBeVisible()
  await inspect()
  await app.keyboard.press("Escape")
  await app.getByRole("button", { name: "Privacy", exact: true }).click()
  await expect(app.getByRole("combobox", { name: "Integration", exact: true })).toBeVisible()
  await inspect()
  await app.getByRole("button", { name: "Settings", exact: true }).click()
  await app.getByLabel("Theme").selectOption("dark")
  await expect(app.locator("html")).toHaveAttribute("data-theme", "dark")
  await app.getByLabel("Language").selectOption("ar")
  await expect(app.locator("html")).toHaveAttribute("dir", "rtl")
  await expect(app.getByRole("button", { name: /Mnemos/ })).toBeVisible()
  await app.getByRole("button", { name: "إعداد السياق", exact: true }).click()
  await app.getByLabel("متابعة محادثة سابقة").check()
  await app.getByLabel("الاسم المستعار للمحادثة").fill("atlas-04")
  await app.getByRole("button", { name: "إعداد المعاينة", exact: true }).click()
  await expect(app.getByLabel("نص السياق")).toHaveValue(/SQLite/)
  await inspect()
  await app.setViewportSize({ width: 688, height: 510 })
  await inspect()
  await app
    .getByRole("complementary")
    .getByRole("button", { name: "الخصوصية", exact: true })
    .click()
  await expect(app.getByRole("combobox", { name: "التكامل", exact: true })).toBeVisible()
  await inspect()
  await app.getByRole("button", { name: "نظرة عامة", exact: true }).click()
  await inspect()
  await app.keyboard.press("Control+i")
  await expect(app.getByRole("dialog")).toBeVisible()
  await inspect()
})
