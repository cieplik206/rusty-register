<script setup lang="ts">
import { Head, router } from "@inertiajs/vue3";
import {
  computed,
  onMounted,
  onBeforeUnmount,
  reactive,
  ref,
  watch,
} from "vue";
import ProductSearch from "@admin/components/blade/ProductSearch.vue";
import Button from "@admin/components/ui/Button.vue";
import { loadTinymce, removeTinymce } from "@admin/plugins/tinymce";
import { $can as can, $csrf } from "@admin/runtime";

type Translation = {
  slug: string;
  title: string;
  excerpt: string;
  content: string;
  image: string;
  meta_title: string;
  meta_description: string;
  ready: boolean;
  image_alt: string;
  caption: string;
  canonical: string;
  link_mode: string;
  external_url: string;
};
type Post = {
  id?: number;
  revision?: number;
  author: string;
  starts_on: string;
  ends_on: string;
  state: string;
  on_blog: boolean;
  on_home: boolean;
  on_news: boolean;
  categories: number[];
  primary_category: number | null;
  products: string[];
  translations: Record<string, Translation>;
};
type Row = {
  id: number;
  locale: string;
  slug: string;
  title: string;
  image: string;
  starts_on: string;
  status: string;
  categories: string[] | null;
  languages: string[];
};
const props = defineProps<{
  locales: string[];
  endpoint: string;
  publicPath: string;
  panel: { ui: { locale: string } };
}>();
const pl = computed(() => props.panel.ui.locale === "pl");
const label = (en: string, polish: string) => (pl.value ? polish : en);
const blank = (): Translation => ({
  slug: "",
  title: "",
  excerpt: "",
  content: "",
  image: "",
  meta_title: "",
  meta_description: "",
  ready: false,
  image_alt: "",
  caption: "",
  canonical: "",
  link_mode: "article",
  external_url: "",
});
const fresh = (): Post => ({
  author: "",
  starts_on: "",
  ends_on: "",
  state: "draft",
  on_blog: true,
  on_home: false,
  on_news: false,
  categories: [],
  primary_category: null,
  products: [],
  translations: {},
});
const post = ref<Post>(fresh()),
  locale = ref(props.locales[0] || "en"),
  editing = ref(false);
const t = computed(() => (post.value.translations[locale.value] ??= blank()));
const mode = ref<"visual" | "html" | "preview">("html"),
  phone = ref(false),
  preview = ref(""),
  message = ref("");
const rows = ref<Row[]>([]),
  more = ref(false),
  page = ref(1),
  filters = reactive({
    q: "",
    locale: "",
    status: "",
    surface: "",
    category: "",
    from: "",
    until: "",
    sort: "",
  });
const baseline = ref(""),
  dirty = computed(
    () => editing.value && JSON.stringify(post.value) !== baseline.value,
  );
const textarea = ref<HTMLTextAreaElement>(),
  skus = computed({
    get: () => post.value.products.join("\n"),
    set: (s: string) => {
      post.value.products = s.split(/[\s,]+/).filter(Boolean);
    },
  });
const picker = ref<{ openDrawer: () => void }>(),
  media = ref<{ name: string; url: string; thumbnail: string }[]>([]),
  mediaQuery = ref("");
async function searchImages() {
  media.value = await (
    await request("/media?q=" + encodeURIComponent(mediaQuery.value))
  ).json();
}
async function upload(file?: File) {
  if (!file) return;
  const form = new FormData();
  form.append("file", file);
  const result = await fetch(props.endpoint + "/media", {
    method: "POST",
    headers: { Accept: "application/json", "X-CSRF-TOKEN": $csrf() },
    body: form,
  });
  if (!result.ok) throw Error(String(result.status));
  const image = await result.json();
  media.value = [image, ...media.value];
  t.value.image = image.url;
}
function insertImage(url: string) {
  const tag = document.createElement("img");
  tag.src = url;
  tag.alt = window.prompt(label("Image description", "Opis zdjęcia")) || "";
  if (mode.value === "visual")
    window.tinymce?.get("blog-visual")?.insertContent(tag.outerHTML);
  else t.value.content += tag.outerHTML;
}
async function checkSkus() {
  const result = await (
    await request("/products/check", "POST", { skus: post.value.products })
  ).json();
  message.value = result.missing.length
    ? label("Missing SKUs", "Brakujące SKU") + ": " + result.missing.join(", ")
    : label("All products found", "Znaleziono wszystkie produkty");
}
function addProducts(list: { sku: string }[]) {
  post.value.products = [
    ...new Set([...post.value.products, ...list.map((p) => p.sku)]),
  ].slice(0, 100);
}
function move(index: number, by: number) {
  const items = post.value.products;
  [items[index], items[index + by]] = [items[index + by], items[index]];
}
type CategoryText = {
  name: string;
  slug: string;
  description: string;
  meta_title: string;
  meta_description: string;
  ready: boolean;
};
type Category = {
  id: number;
  revision: number;
  admin_name: string;
  translations: Record<string, CategoryText>;
};
const categories = ref<Category[]>([]),
  showCategories = ref(false);
const blankCategory = () => ({
  id: 0,
  revision: 0,
  admin_name: "",
  name: "",
  slug: "",
  description: "",
  meta_title: "",
  meta_description: "",
  ready: false,
});
const category = ref(blankCategory());
async function loadCategories() {
  categories.value = await (await request("/categories")).json();
}
function selectCategory(c: Category) {
  category.value = {
    ...blankCategory(),
    ...c.translations[locale.value],
    id: c.id,
    revision: c.revision,
    admin_name: c.admin_name,
  };
}
async function saveCategory() {
  const c = category.value;
  await request(
    "/categories" + (c.id ? "/" + c.id : ""),
    c.id ? "PUT" : "POST",
    { ...c, locale: locale.value },
  );
  await loadCategories();
  category.value = blankCategory();
}
async function deleteCategory() {
  const c = category.value;
  if (!c.id || !window.confirm(label("Delete category?", "Usunąć kategorię?")))
    return;
  await request("/categories/" + c.id, "DELETE", { revision: c.revision });
  await loadCategories();
  category.value = blankCategory();
}
const sectionDivider = "<!-- article-section -->";
const sections = computed(() => t.value.content.split(sectionDivider));
const sectionKind = ref("text");
function addSection() {
  const html: Record<string, string> = {
    text: "<p></p>",
    image: "<figure><figcaption></figcaption></figure>",
    mixed:
      "<section><figure><figcaption></figcaption></figure><p></p></section>",
    html: "<div></div>",
  };
  mode.value = "html";
  t.value.content =
    (t.value.content ? t.value.content + sectionDivider : "") +
    html[sectionKind.value];
}
function moveSection(index: number, by: number) {
  const parts = [...sections.value];
  [parts[index], parts[index + by]] = [parts[index + by], parts[index]];
  mode.value = "html";
  t.value.content = parts.join(sectionDivider);
}
function duplicate() {
  const target = window.prompt(
    label("Target language", "Język docelowy"),
    props.locales.find((l) => l !== locale.value),
  );
  if (!target || target === locale.value || !props.locales.includes(target))
    return;
  if (
    post.value.translations[target]?.title &&
    !window.confirm(label("Overwrite translation?", "Nadpisać tłumaczenie?"))
  )
    return;
  post.value.translations[target] = { ...t.value, ready: false };
  locale.value = target;
}
async function request(path: string, method = "GET", body?: unknown) {
  const res = await fetch(props.endpoint + path, {
    method,
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      "X-CSRF-TOKEN": $csrf(),
    },
    body: JSON.stringify(body),
  });
  if (!res.ok)
    throw Error(
      res.status === 409
        ? label(
            "Revision conflict. Your edits are still here.",
            "Konflikt rewizji. Twoje zmiany są zachowane.",
          )
        : String(res.status) + " " + res.statusText,
    );
  return res;
}
async function run(fn: () => Promise<void>) {
  message.value = "";
  try {
    await fn();
  } catch (err) {
    message.value = String(err);
  }
}
async function list() {
  const params = new URLSearchParams(
    Object.entries(filters).filter(([, v]) => v),
  );
  params.set("page", String(page.value));
  const result = await (await request("/posts?" + params)).json();
  rows.value = result.posts;
  more.value = result.more;
}
async function open(id?: number, language?: string) {
  const value = id ? await (await request("/posts/" + id)).json() : fresh();
  locale.value = language || props.locales[0] || "en";
  value.translations[locale.value] ??= blank();
  post.value = value;
  editing.value = true;
  mode.value = "html";
  baseline.value = JSON.stringify(value);
}
function discard() {
  return (
    !dirty.value ||
    window.confirm(
      label("Discard unsaved edits?", "Odrzucić niezapisane zmiany?"),
    )
  );
}
async function save() {
  const value = post.value;
  const publication = can("blog.publish")
    ? {
        state: value.state,
        ready: t.value.ready,
        starts_on: value.starts_on || undefined,
        ends_on: value.ends_on || "",
        on_blog: value.on_blog,
        on_home: value.on_home,
        on_news: value.on_news,
      }
    : {};
  const { ready: _, ...translation } = t.value;
  const res = await request(
    "/posts" + (value.id ? "/" + value.id : ""),
    value.id ? "PUT" : "POST",
    {
      ...translation,
      ...publication,
      revision: value.revision,
      author: value.author,
      products: value.products,
      categories: value.categories,
      primary_category: value.primary_category,
      locale: locale.value,
    },
  );
  const saved = await res.json();
  const others = { ...post.value.translations };
  delete others[locale.value];
  await open(saved.id, locale.value);
  Object.assign(post.value.translations, others);
  await list();
}
async function remove() {
  if (
    !post.value.id ||
    !window.confirm(label("Delete this article?", "Usunąć ten wpis?"))
  )
    return;
  await request("/posts/" + post.value.id, "DELETE", {
    revision: post.value.revision,
  });
  editing.value = false;
  await list();
}
const stop = router.on("before", () => discard());
function unload(e: BeforeUnloadEvent) {
  if (dirty.value) {
    e.preventDefault();
    e.returnValue = "";
  }
}
watch(
  [mode, locale, editing],
  async (_, __, onCleanup) => {
    let active = true;
    onCleanup(() => {
      active = false;
      removeTinymce("textarea#blog-visual");
    });
    if (!editing.value) return;
    if (mode.value === "preview") {
      preview.value = "";
      await run(async () => {
        const html = await (
          await request("/preview", "POST", {
            ...t.value,
            locale: locale.value,
            products: post.value.products,
            author: post.value.author,
          })
        ).text();
        if (active) {
          const document = new DOMParser().parseFromString(html, "text/html");
          document.querySelectorAll("script, iframe, link[rel=modulepreload]").forEach((node) => node.remove());
          for (const link of document.querySelectorAll<HTMLLinkElement>("link[href]")) {
            if (new URL(link.getAttribute("href")!, window.location.href).origin !== window.location.origin) {
              link.remove();
            }
          }
          preview.value = "<!doctype html>" + document.documentElement.outerHTML;
        }
      });
      return;
    }
    if (mode.value !== "visual" || !textarea.value) return;
    const target = textarea.value,
      translation = t.value;
    await run(async () => {
      const tiny = await loadTinymce();
      if (!active) return;
      await tiny.init({
        target,
        license_key: "gpl",
        plugins: "lists link image table",
        toolbar:
          "undo redo | blocks bold italic blockquote | bullist numlist | link image table",
        image_caption: true,
        protect: [/<!-- article-section -->/g],
        convert_urls: false,
        paste_data_images: false,
        skin: document.documentElement.classList.contains("dark")
          ? "oxide-dark"
          : "oxide",
        setup: (editor: {
          on: (s: string, cb: () => void) => void;
          getContent: () => string;
        }) =>
          editor.on("input change undo redo", () => {
            translation.content = editor.getContent();
          }),
      });
    });
  },
  { flush: "post" },
);
onMounted(() => {
  window.addEventListener("beforeunload", unload);
  void run(async () => {
    await Promise.all([list(), loadCategories()]);
  });
});
onBeforeUnmount(() => {
  stop();
  window.removeEventListener("beforeunload", unload);
});
</script>
<template>
  <Head :title="label('Blog and news', 'Blog i aktualności')" />
  <main class="space-y-5 text-gray-800 dark:text-white">
    <h1 class="text-xl font-bold">
      {{ label("Blog and news", "Blog i aktualności") }}
    </h1>
    <p v-if="message" role="alert">{{ message }}</p>
    <template v-if="!editing">
      <form
        class="flex flex-wrap gap-3"
        @submit.prevent="
          page = 1;
          run(list);
        "
      >
        <input
          v-model="filters.q"
          :placeholder="label('Title, URL, content', 'Tytuł, adres, treść')"
        />
        <select v-model="filters.locale">
          <option value="">
            {{ label("All languages", "Wszystkie języki") }}
          </option>
          <option v-for="l in locales" :key="l">{{ l }}</option>
        </select>
        <select v-model="filters.status">
          <option value="">
            {{ label("All statuses", "Wszystkie statusy") }}
          </option>
          <option
            v-for="s in [
              'draft',
              'scheduled',
              'published',
              'disabled',
              'expired',
            ]"
            :key="s"
          >
            {{ s }}
          </option>
        </select>
        <select v-model="filters.surface">
          <option value="">
            {{ label("All placements", "Wszystkie miejsca") }}
          </option>
          <option v-for="s in ['blog', 'news', 'home']" :key="s">
            {{ s }}
          </option>
        </select>
        <select v-model="filters.category">
          <option value="">
            {{ label("All categories", "Wszystkie kategorie") }}
          </option>
          <option v-for="c in categories" :key="c.id" :value="String(c.id)">
            {{ c.admin_name }}
          </option>
        </select>
        <label
          >{{ label("From", "Od") }}
          <input type="date" v-model="filters.from" /></label
        ><label
          >{{ label("To", "Do") }} <input type="date" v-model="filters.until"
        /></label>
        <select v-model="filters.sort">
          <option value="">{{ label("Newest", "Najnowsze") }}</option>
          <option value="oldest">{{ label("Oldest", "Najstarsze") }}</option>
          <option value="title">{{ label("Title", "Tytuł") }}</option>
        </select>
        <Button type="submit">{{ label("Search", "Szukaj") }}</Button
        ><Button v-if="can('blog.create')" @click="run(() => open())">{{
          label("New post", "Nowy wpis")
        }}</Button>
        <a :href="'/' + locale + '/' + publicPath + '/rss.xml'">RSS</a>
      </form>
      <Button
        v-if="can('blog.categories')"
        @click="showCategories = !showCategories"
        >{{ label("Categories", "Kategorie") }}</Button
      >
      <section v-if="showCategories">
        <div class="flex flex-wrap gap-2">
          <Button
            v-for="c in categories"
            :key="c.id"
            @click="selectCategory(c)"
            >{{ c.admin_name }}</Button
          ><Button @click="category = blankCategory()">{{
            label("New category", "Nowa kategoria")
          }}</Button>
        </div>
        <form class="grid gap-2" @submit.prevent="run(saveCategory)">
          <select v-model="locale" @change="category = blankCategory()">
            <option v-for="l in locales" :key="l">{{ l }}</option>
          </select>
          <label
            >{{ label("Administrative name", "Nazwa administracyjna") }}
            <input required v-model="category.admin_name"
          /></label>
          <label
            >{{ label("Public name", "Nazwa publiczna") }}
            <input required v-model="category.name"
          /></label>
          <label>Slug <input required v-model="category.slug" /></label
          ><label
            >{{ label("Description", "Opis") }}
            <textarea v-model="category.description" />
          </label>
          <label
            >SEO <input v-model="category.meta_title" /><textarea
              v-model="category.meta_description"
            />
          </label>
          <label
            ><input type="checkbox" v-model="category.ready" />
            {{ label("Ready", "Gotowa") }}</label
          ><Button type="submit">{{
            label("Save category", "Zapisz kategorię")
          }}</Button
          ><Button v-if="category.id" @click="run(deleteCategory)">{{
            label("Delete category", "Usuń kategorię")
          }}</Button>
        </form>
      </section>
      <table class="w-full">
        <tbody>
          <tr v-for="row in rows" :key="row.id + row.locale">
            <td><img v-if="row.image" :src="row.image" alt="" width="64" /></td>
            <td>
              <button @click="run(() => open(row.id, row.locale))">
                {{ row.title }}
              </button>
            </td>
            <td>{{ row.languages.join(", ") }}</td>
            <td>{{ row.categories?.join(", ") }}</td>
            <td>{{ row.status }}</td>
            <td>{{ row.starts_on }}</td>
          </tr>
        </tbody>
      </table>
      <Button
        :disabled="page === 1"
        @click="
          page--;
          run(list);
        "
        >‹</Button
      >
      {{ page }}
      <Button
        :disabled="!more"
        @click="
          page++;
          run(list);
        "
        >›</Button
      >
    </template>
    <form v-else class="grid max-w-4xl gap-3" @submit.prevent="run(save)">
      <div class="flex flex-wrap gap-3">
        <Button @click="discard() && (editing = false)">{{
          label("List", "Lista")
        }}</Button>
        <Button
          type="submit"
          v-if="can(post.id ? 'blog.edit' : 'blog.create')"
          >{{ label("Save language", "Zapisz wersję językową") }}</Button
        >
        <Button v-if="post.id && can('blog.delete')" @click="run(remove)">{{
          label("Delete", "Usuń")
        }}</Button>
        <span v-if="dirty">{{
          label("Unsaved changes", "Niezapisane zmiany")
        }}</span>
      </div>
      <label
        >{{ label("Language", "Język") }}
        <select v-model="locale">
          <option v-for="l in locales" :key="l">{{ l }}</option>
        </select></label
      >
      <Button v-if="locales.length > 1" @click="duplicate">{{
        label("Copy translation", "Powiel tłumaczenie")
      }}</Button>
      <fieldset>
        <legend>{{ label("Categories", "Kategorie") }}</legend>
        <label v-for="c in categories" :key="c.id"
          ><input
            type="checkbox"
            v-model="post.categories"
            :value="c.id"
            @change="
              !post.categories.includes(post.primary_category || 0) &&
              (post.primary_category = null)
            "
          />
          {{ c.admin_name }}
        </label>
        <label
          >{{ label("Primary category", "Kategoria główna") }}
          <select v-model="post.primary_category">
            <option :value="null">—</option>
            <option
              v-for="c in categories.filter((c) =>
                post.categories.includes(c.id),
              )"
              :key="c.id"
              :value="c.id"
            >
              {{ c.admin_name }}
            </option>
          </select></label
        >
      </fieldset>
      <label
        >{{ label("Title", "Tytuł") }}
        <input required v-model="t.title" /></label
      ><label>Slug <input required v-model="t.slug" /></label>
      <label
        >{{ label("Author", "Autor") }} <input v-model="post.author" /></label
      ><label
        >{{ label("Excerpt", "Zajawka") }} <textarea v-model="t.excerpt" />
      </label>
      <div class="flex gap-2">
        <Button @click="mode = 'visual'">{{
          label("Visual editor", "Edycja wizualna")
        }}</Button
        ><Button @click="mode = 'html'">HTML</Button
        ><Button @click="mode = 'preview'">{{
          label("Preview", "Podgląd")
        }}</Button>
      </div>
      <div class="flex flex-wrap gap-2">
        <select
          v-model="sectionKind"
          :aria-label="label('Section type', 'Typ sekcji')"
        >
          <option value="text">{{ label("Text", "Tekst") }}</option>
          <option value="image">{{ label("Photo", "Zdjęcie") }}</option>
          <option value="mixed">
            {{ label("Text and photo", "Tekst i zdjęcie") }}
          </option>
          <option value="html">HTML</option></select
        ><Button @click="addSection">{{
          label("Add section", "Dodaj sekcję")
        }}</Button>
      </div>
      <ol v-if="sections.length > 1">
        <li v-for="(_, i) in sections" :key="i">
          {{ label("Section", "Sekcja") }} {{ i + 1 }}
          <button type="button" :disabled="i === 0" @click="moveSection(i, -1)">
            ↑
          </button>
          <button
            type="button"
            :disabled="i + 1 === sections.length"
            @click="moveSection(i, 1)"
          >
            ↓
          </button>
        </li>
      </ol>
      <textarea
        v-if="mode === 'html'"
        aria-label="HTML"
        rows="12"
        v-model="t.content"
      />
      <textarea
        v-else-if="mode === 'visual'"
        id="blog-visual"
        ref="textarea"
        :value="t.content"
      />
      <template v-else
        ><label
          ><input type="checkbox" v-model="phone" />
          {{ label("Phone", "Telefon") }}</label
        ><iframe
          sandbox="allow-same-origin"
          :title="label('Preview', 'Podgląd')"
          :srcdoc="preview"
          :style="{
            width: phone ? 'min(390px,100%)' : '100%',
            height: '600px',
          }"
      /></template>
      <label>{{ label("Cover", "Okładka") }} <input v-model="t.image" /></label
      ><label>ALT <input v-model="t.image_alt" /></label
      ><label
        >{{ label("Caption", "Podpis") }} <input v-model="t.caption"
      /></label>
      <label
        >{{ label("Link type", "Rodzaj odnośnika") }}
        <select v-model="t.link_mode">
          <option value="article">{{ label("Article", "Artykuł") }}</option>
          <option value="external">
            {{ label("External link", "Link zewnętrzny") }}
          </option>
          <option value="static">
            {{ label("No link", "Bez odnośnika") }}
          </option>
        </select></label
      >
      <label v-if="t.link_mode === 'external'"
        >URL <input type="url" required v-model="t.external_url" /></label
      ><label
        >{{ label("Canonical URL", "Adres kanoniczny") }}
        <input type="url" v-model="t.canonical"
      /></label>
      <label
        >{{ label("SEO title", "Tytuł SEO") }}
        <input v-model="t.meta_title" /></label
      ><label
        >{{ label("SEO description", "Opis SEO") }}
        <textarea v-model="t.meta_description" />
      </label>
      <fieldset
        v-if="can('blog.media')"
        class="space-y-2"
        @dragover.prevent
        @drop.prevent="run(() => upload($event.dataTransfer?.files[0]))"
      >
        <legend>{{ label("Image library", "Biblioteka zdjęć") }}</legend>
        <input
          type="file"
          accept="image/jpeg,image/png,image/webp"
          @change="
            run(() => upload(($event.target as HTMLInputElement).files?.[0]))
          "
        />
        <input
          v-model="mediaQuery"
          :aria-label="label('Image name', 'Nazwa zdjęcia')"
        /><Button @click="run(searchImages)">{{
          label("Find images", "Szukaj zdjęć")
        }}</Button>
        <div class="flex flex-wrap gap-3">
          <figure v-for="m in media" :key="m.url">
            <img :src="m.thumbnail" :alt="m.name" width="100" /><Button
              @click="t.image = m.url"
              >{{ label("Set cover", "Ustaw okładkę") }}</Button
            ><Button @click="insertImage(m.url)">{{
              label("Insert", "Wstaw")
            }}</Button>
          </figure>
        </div>
      </fieldset>
      <div>
        <Button @click="picker?.openDrawer()">{{
          label("Choose products", "Wybierz produkty")
        }}</Button>
        <ProductSearch
          ref="picker"
          :endpoint="endpoint + '/products'"
          :query-params="{locale}"
          :added-product-ids="[]"
          @onProductAdded="addProducts"
        />
        <ol>
          <li v-for="(sku, i) in post.products" :key="sku">
            {{ sku }}
            <button type="button" :disabled="i === 0" @click="move(i, -1)">
              ↑
            </button>
            <button
              type="button"
              :disabled="i + 1 === post.products.length"
              @click="move(i, 1)"
            >
              ↓
            </button>
            <button type="button" @click="post.products.splice(i, 1)">×</button>
          </li>
        </ol>
      </div>
      <label>SKU <textarea v-model="skus" /></label
      ><Button @click="run(checkSkus)">{{
        label("Check SKUs", "Sprawdź SKU")
      }}</Button>
      <fieldset v-if="can('blog.publish')" class="grid gap-2">
        <legend>{{ label("Publication", "Publikacja") }}</legend>
        <select v-model="post.state">
          <option value="draft">{{ label("Draft", "Szkic") }}</option>
          <option value="enabled">{{ label("Enabled", "Włączony") }}</option>
          <option value="disabled">{{ label("Disabled", "Wyłączony") }}</option>
        </select>
        <label
          ><input type="checkbox" v-model="t.ready" />
          {{ label("Translation ready", "Tłumaczenie gotowe") }}</label
        >
        <label
          >{{ label("From start of day", "Od początku dnia") }}
          <input type="date" v-model="post.starts_on" /></label
        ><label
          >{{ label("Until start of day", "Do początku dnia") }}
          <input type="date" v-model="post.ends_on"
        /></label>
        <label><input type="checkbox" v-model="post.on_blog" /> Blog</label
        ><label
          ><input type="checkbox" v-model="post.on_news" />
          {{ label("News", "Aktualności") }}</label
        ><label
          ><input type="checkbox" v-model="post.on_home" />
          {{ label("Homepage", "Strona główna") }}</label
        >
      </fieldset>
    </form>
  </main>
</template>
<style scoped>
input:not([type="checkbox"]),
textarea,
select {
  border: 1px solid currentColor;
  border-radius: 0.3rem;
  padding: 0.4rem;
  background: var(--rr-surface, Canvas);
  color: inherit;
}
label textarea {
  display: block;
  width: 100%;
}
</style>
