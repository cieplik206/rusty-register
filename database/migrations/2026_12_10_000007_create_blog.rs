use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for statement in [
        "CREATE TABLE blog_media (id serial PRIMARY KEY, channel text NOT NULL, name text NOT NULL, path text NOT NULL UNIQUE, thumbnail text NOT NULL)",
        "CREATE TABLE blog_posts (
            id serial PRIMARY KEY, channel text NOT NULL, author text NOT NULL DEFAULT '',
            state text NOT NULL DEFAULT 'draft' CHECK (state IN ('draft','enabled','disabled')),
            starts_on date NOT NULL DEFAULT CURRENT_DATE, ends_on date, timezone text NOT NULL DEFAULT 'UTC',
            on_blog boolean NOT NULL DEFAULT true, on_news boolean NOT NULL DEFAULT false,
            on_home boolean NOT NULL DEFAULT false, revision integer NOT NULL DEFAULT 1,
            CHECK (ends_on IS NULL OR ends_on > starts_on), UNIQUE(channel,id))",
        "CREATE TABLE blog_post_translations (
            channel text NOT NULL, post_id integer NOT NULL, locale text NOT NULL,
            title text NOT NULL, excerpt text NOT NULL DEFAULT '', content text NOT NULL DEFAULT '',
            image text NOT NULL DEFAULT '', image_alt text NOT NULL DEFAULT '', caption text NOT NULL DEFAULT '',
            meta_title text NOT NULL DEFAULT '', meta_description text NOT NULL DEFAULT '', canonical text NOT NULL DEFAULT '',
            link_mode text NOT NULL DEFAULT 'article' CHECK (link_mode IN ('article','external','static')),
            external_url text NOT NULL DEFAULT '', ready boolean NOT NULL DEFAULT false,
            CHECK (link_mode <> 'external' OR external_url ~* '^https?://[^/[:space:]]+'),
            PRIMARY KEY(channel,locale,post_id), FOREIGN KEY(channel,post_id) REFERENCES blog_posts(channel,id) ON DELETE CASCADE)",
        "CREATE TABLE blog_post_urls (
            channel text NOT NULL, locale text NOT NULL, slug text NOT NULL, post_id integer NOT NULL,
            is_current boolean NOT NULL, PRIMARY KEY(channel,locale,slug),
            FOREIGN KEY(channel,locale,post_id) REFERENCES blog_post_translations ON DELETE CASCADE)",
        "CREATE UNIQUE INDEX blog_post_current_url ON blog_post_urls(channel,locale,post_id) WHERE is_current",
        "CREATE TABLE blog_categories (
            id serial PRIMARY KEY, channel text NOT NULL, admin_name text NOT NULL, revision integer NOT NULL DEFAULT 1,
            UNIQUE(channel,id))",
        "CREATE TABLE blog_category_translations (
            channel text NOT NULL, category_id integer NOT NULL, locale text NOT NULL, name text NOT NULL,
            description text NOT NULL DEFAULT '', meta_title text NOT NULL DEFAULT '', meta_description text NOT NULL DEFAULT '',
            ready boolean NOT NULL DEFAULT false, PRIMARY KEY(channel,locale,category_id),
            FOREIGN KEY(channel,category_id) REFERENCES blog_categories(channel,id) ON DELETE CASCADE)",
        "CREATE TABLE blog_category_urls (
            channel text NOT NULL, locale text NOT NULL, slug text NOT NULL, category_id integer NOT NULL,
            is_current boolean NOT NULL, PRIMARY KEY(channel,locale,slug),
            FOREIGN KEY(channel,locale,category_id) REFERENCES blog_category_translations ON DELETE CASCADE)",
        "CREATE UNIQUE INDEX blog_category_current_url ON blog_category_urls(channel,locale,category_id) WHERE is_current",
        "CREATE TABLE blog_post_categories (
            channel text NOT NULL, post_id integer NOT NULL, category_id integer NOT NULL, is_primary boolean NOT NULL DEFAULT false,
            PRIMARY KEY(post_id,category_id), FOREIGN KEY(channel,post_id) REFERENCES blog_posts(channel,id) ON DELETE CASCADE,
            FOREIGN KEY(channel,category_id) REFERENCES blog_categories(channel,id) ON DELETE CASCADE)",
        "CREATE UNIQUE INDEX blog_primary_category ON blog_post_categories(post_id) WHERE is_primary",
        "CREATE TABLE blog_post_products (post_id integer NOT NULL REFERENCES blog_posts ON DELETE CASCADE,
            sku text NOT NULL, position integer NOT NULL, PRIMARY KEY(post_id,sku), UNIQUE(post_id,position))",
        "CREATE INDEX blog_product_posts ON blog_post_products(sku,post_id)",
        "CREATE INDEX blog_post_schedule ON blog_posts(channel,starts_on DESC,id DESC) WHERE state='enabled'",
        "CREATE VIEW blog_public_posts AS SELECT p.id,p.channel,t.locale,u.slug,p.author,p.starts_on,p.ends_on,
            p.on_blog,p.on_news,p.on_home,t.title,t.excerpt,t.content,t.image,t.image_alt,t.caption,
            t.meta_title,t.meta_description,t.canonical,t.link_mode,t.external_url
            FROM blog_posts p JOIN blog_post_translations t ON t.post_id=p.id
            JOIN blog_post_urls u ON (u.channel,u.locale,u.post_id)=(t.channel,t.locale,t.post_id) AND u.is_current
            JOIN channels ch ON ch.code=p.channel JOIN locales l ON l.code=t.locale
            JOIN channel_locales cl ON cl.channel_id=ch.id AND cl.locale_id=l.id
            WHERE t.ready AND p.state='enabled' AND CURRENT_TIMESTAMP >= (p.starts_on::timestamp AT TIME ZONE p.timezone)
            AND (p.ends_on IS NULL OR CURRENT_TIMESTAMP < (p.ends_on::timestamp AT TIME ZONE p.timezone))",
    ] {
        tx.query(statement).statement().await?;
    }
    Ok(())
}
