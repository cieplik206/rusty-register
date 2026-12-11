<!-- Ported from resources/views/admin/configuration/custom-views/category-menu.html -->
<script setup lang="ts">

</script>

<template>
    <!-- Category Layouts -->
    <div class="flex gap-4">
        <!-- Default Menu -->
        <Dialog class="[&>*>*>.box-shadow]:max-w-250!" :slot-attrs="{ 'content': { 'class': 'border-none!' } }"><template #toggle>
                <button type="button">
                    <p class="text-sm text-blue-600 transition-all hover:underline">
                        {{ $t('admin::app.configuration.index.general.design.menu-category.preview-default') }}
    </p>
                </button>
            </template><template #header>
                <p class="text-base font-semibold text-gray-800 dark:text-white">
                    {{ $t('admin::app.configuration.index.general.design.menu-category.default') }}
    </p>
            </template><template #content>
                <img
                    class="border border-gray-200"
                    :src="$asset('images/configuration/default-menu.svg')"
                    :alt="$t('admin::app.configuration.index.general.design.menu-category.default')"
                >
            </template>

        </Dialog>
        <!-- Sidebar Menu -->
        <Dialog class="[&>*>*>.box-shadow]:max-w-250!" :slot-attrs="{ 'content': { 'class': 'border-none!' } }"><template #toggle>
                <button type="button">
                    <p class="text-sm text-blue-600 transition-all hover:underline">
                        {{ $t('admin::app.configuration.index.general.design.menu-category.preview-sidebar') }}
    </p>
                </button>
            </template><template #header>
                <p class="text-base font-semibold text-gray-800 dark:text-white">
                    {{ $t('admin::app.configuration.index.general.design.menu-category.sidebar') }}
    </p>
            </template><template #content>
                <img
                    class="border border-gray-200"
                    :src="$asset('images/configuration/side-bar-menu.svg')"
                    :alt="$t('admin::app.configuration.index.general.design.menu-category.sidebar')"
                >
            </template>

        </Dialog></div>
</template>
