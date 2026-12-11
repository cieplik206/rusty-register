<!-- hand-maintained, ported from resources/views/admin/catalog/products/edit.html -->
<script setup lang="ts">
import SectionOutlet from '@admin/sections/SectionOutlet.vue'
import FormPage from '@admin/components/page/FormPage.vue'
import IncludeCatalogProductsEditCategories from '../../../../admin/screens/catalog/products/edit/categories/Partial.vue'
import IncludeCatalogProductsEditChannels from '../../../../admin/screens/catalog/products/edit/channels/Partial.vue'
import IncludeCatalogProductsEditControls from '../../../../admin/screens/catalog/products/edit/controls/Partial.vue'
import IncludeCatalogProductsEditImages from '../../../../admin/screens/catalog/products/edit/images/Partial.vue'
import IncludeCatalogProductsEditInventories from '../../../../admin/screens/catalog/products/edit/inventories/Partial.vue'
import IncludeCatalogProductsEditLinks from '../../../../admin/screens/catalog/products/edit/links/Partial.vue'
import IncludeCatalogProductsEditPriceGroup from '../../../../admin/screens/catalog/products/edit/price/group/Partial.vue'
import IncludeCatalogProductsEditVideos from '../../../../admin/screens/catalog/products/edit/videos/Partial.vue'
</script>

<template>
    <FormPage
        :title="$t('admin::app.catalog.products.edit.title')"
        :back-url="$route('admin.catalog.products.index')"
        :save-label="$t('admin::app.catalog.products.edit.save-btn')"
        method="PUT"
        enctype="multipart/form-data"
    >
        <template #actions>
            <a class="secondary-button" :href="$route('admin.catalog.products.presentation', $page.props.product.id)">
                {{ $t('admin::app.catalog.presentation.title') }}
            </a>
            <a v-if="$truthy($page.props.product?.status) && $truthy($page.props.product?.visible_individually) && $page.props.product?.url_key"
               :href="$route('shop.product_or_category.index', $page.props.product.url_key)"
               class="secondary-button" target="_blank">
                {{ $t('admin::app.catalog.products.edit.preview') }}
            </a>
        </template>
        <template #toolbar>
            <!-- Channel and Locale Switcher -->
            <div class="mt-7 flex items-center justify-between gap-4 max-md:flex-wrap">
                <div class="flex items-center gap-x-1">
                    <!-- Channel Switcher -->
                    <Dropdown :class="($len(($core.getAllChannels())) <= 1 ? 'hidden' : '')" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #toggle>
                            <button
                                type="button"
                                class="transparent-button px-1 py-1.5 hover:bg-gray-200 focus:bg-gray-200 dark:text-white dark:hover:bg-gray-800 dark:focus:bg-gray-800"
                            >
                                <span class="icon-store text-2xl"></span>

                                <span>{{ ($core.getRequestedChannel())?.name }}</span>

                                <input
                                    type="hidden"
                                    name="channel"
                                    :value="($core.getRequestedChannel())?.code"
                                />

                                <span class="icon-sort-down text-2xl"></span>
                            </button>
                        </template><template #content>
                            <template v-for="(channel, idx1) in $values(($core.getAllChannels()))" :key="idx1">
    <a
                                    :href="`?${$httpBuildQuery({ 'channel': channel?.code, 'locale': ((((((channel !== undefined) && !(channel == null)) && (channel?.default_locale !== undefined)) && !(channel?.default_locale == null)) && (channel?.default_locale?.code !== undefined)) && !(channel?.default_locale?.code == null) ? channel?.default_locale?.code : ($page.props.editLocale)?.code) })}`"
                                    class="flex cursor-pointer gap-2.5 px-5 py-2 text-base hover:bg-gray-100 dark:text-white dark:hover:bg-gray-950"

                                >
                                    {{ channel?.name }}
                                </a>
                            </template>
    </template>
                        <!-- Dropdown Toggler -->

                        <!-- Dropdown Content -->

                    </Dropdown>
                    <!-- Locale Switcher -->
                    <Dropdown :class="($len(($core.getRequestedChannel())?.locales) <= 1 ? 'hidden' : '')" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #toggle>
                            <button
                                type="button"
                                class="transparent-button px-1 py-1.5 hover:bg-gray-200 focus:bg-gray-200 dark:text-white dark:hover:bg-gray-800 dark:focus:bg-gray-800"
                            >
                                <span class="icon-language text-2xl"></span>

                                <span>{{ ($page.props.editLocale)?.name }}</span>

                                <input
                                    type="hidden"
                                    name="locale"
                                    :value="($page.props.editLocale)?.code"
                                />

                                <span class="icon-sort-down text-2xl"></span>
                            </button>
                        </template><template #content>
                            <template v-for="(locale, idx1) in $iter($sort(($core.getRequestedChannel())?.locales, { attribute: 'name' }))" :key="idx1">
    <a
                                    :href="`?${$httpBuildQuery({ 'channel': ($core.getRequestedChannel())?.code, 'locale': locale?.code })}`"
                                    :class="`flex gap-2.5 px-5 py-2 text-base cursor-pointer hover:bg-gray-100 dark:hover:bg-gray-950 dark:text-white ${(locale?.code == ($page.props.editLocale)?.code ? 'bg-gray-100 dark:bg-gray-950' : '')}`"

                                >
                                    {{ locale?.name }}
                                </a>
                            </template>
    </template>
                        <!-- Dropdown Toggler -->

                        <!-- Dropdown Content -->

                    </Dropdown>
    </div>
            </div>

        </template>
        <template #columns>
                <template v-for="([column, groups], idx1) in $entries(($page.props.columnGroups))" :key="idx1">

                    <div :class="`flex flex-col gap-2 ${(($int(column)) == 1 ? 'flex-1 max-xl:flex-auto' : 'w-90 max-w-full max-sm:w-full')}`">
                        <template v-for="(group, idx2) in $values(groups)" :key="idx2">
                            <template v-if="!((group?.code == 'inventories') && ($truthy($page.props.product?.is_composite) || ($page.props.product?.type == 'downloadable')))">
                            <template v-if="!((group?.code == 'rma') && (!$in($page.props.product?.type, $split($core.getConfigData('sales.rma.setting.select_allowed_product_type'), ',')) && (($page.props.product?.type != 'simple') && !$truthy($page.props.product?.parent_id))))">
                            <template v-if="$truthy(($len((group?.editable_attributes)) > 0))">

                                <div class="box-shadow relative rounded-sm bg-white p-4 dark:bg-gray-900">
                                    <p
                                        class="mb-4 text-base font-semibold text-gray-800 dark:text-white"

                                    >
                                        {{ group?.name }}
                                    </p>

                                    <template v-if="group?.code == 'meta_description'">
    <SeoPreview />
    </template>
                                    <template v-for="(attribute, idx3) in $values((group?.editable_attributes))" :key="idx3">

                                        <FormField class="last:mb-0!">
                                            <FormLabel>
                                                {{ attribute?.admin_name }}<template v-if="$truthy(attribute?.is_required)"><span class="required"></span></template>

                                                <template v-if="$truthy(attribute?.value_per_channel) && ($len(($core.getAllChannels())) > 1)">
    <span
                                                        class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"

                                                    >
                                                        {{ ($core.getRequestedChannel())?.name }}
                                                    </span>
                                                </template>
                                                <template v-if="$truthy(attribute?.value_per_locale)">
    <span
                                                        class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"

                                                    >
                                                        {{ ($page.props.editLocale)?.name }}
                                                    </span>
                                                </template>
    </FormLabel>
                                            <IncludeCatalogProductsEditControls :scope="{ attribute: (attribute), channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), customAttributes: (group?.editable_attributes), group, groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)), product: ($page.props.product) }" />
                                            <FormError :control-name="$cat(attribute?.code, ($in(attribute?.type, ['multiselect', 'checkbox']) ? '[]' : ''))" />
    </FormField>

                                    </template>
                                    <template v-if="group?.code == 'price'"><IncludeCatalogProductsEditPriceGroup :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), customAttributes: (group?.editable_attributes), group, groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" /></template>
                                    <template v-if="group?.code == 'inventories'"><IncludeCatalogProductsEditInventories :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), customAttributes: (group?.editable_attributes), group, groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" /></template>
    </div>

                            </template>
    </template></template></template>
                        <template v-if="($int(column)) == 1">
    <!-- Images View Blade File -->
                            <IncludeCatalogProductsEditImages :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                            <!-- Videos View Blade File -->
                            <IncludeCatalogProductsEditVideos :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                            <!-- Product Type View Blade File -->
                            <component :is="$include($cat('admin.catalog.products.edit.types.', $page.props.product?.type))" :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                            <!-- Related, Cross Sells, Up Sells View Blade File -->
                            <IncludeCatalogProductsEditLinks :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                            <!-- Include Product Type Additional Blade Files If Any -->
                            <template v-for="(view, idx2) in $iter($page.props.product?.additional_views)" :key="idx2">
    <component :is="$include(view)" :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)), view }" />
    </template>
    </template><template v-else-if="!$truthy((($len(($page.props.columnGroups)) != 2)))">
    <!-- Channels View Blade File -->
                            <IncludeCatalogProductsEditChannels :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                            <!-- Categories View Blade File -->
                            <IncludeCatalogProductsEditCategories :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
    </template>
    </div>

                    <template v-if="$truthy((($len(($page.props.columnGroups)) != 2))) && ((($int(column)) == 1) || (($int(column)) == 2))">
    <div class="w-90 max-w-full max-sm:w-full">
                            <template v-if="($int(column)) == 2">
    <!-- Images View Blade File -->
                                <IncludeCatalogProductsEditImages :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                                <!-- Videos View Blade File -->
                                <IncludeCatalogProductsEditVideos :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                                <!-- Product Type View Blade File -->
                                <component :is="$include($cat('admin.catalog.products.edit.types.', $page.props.product?.type))" :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                                <!-- Related, Cross Sells, Up Sells View Blade File -->
                                <IncludeCatalogProductsEditLinks :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                                <!-- Include Product Type Additional Blade Files If Any -->
                                <template v-for="(view, idx2) in $iter($page.props.product?.additional_views)" :key="idx2">
    <component :is="$include(view)" :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)), view }" />
    </template>
    </template>
                            <!-- Channels View Blade File -->
                            <IncludeCatalogProductsEditChannels :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
                            <!-- Categories View Blade File -->
                            <IncludeCatalogProductsEditCategories :scope="{ channels: ($core.getAllChannels()), column: ($int(column)), currentChannel: ($core.getRequestedChannel()), currentLocale: ($page.props.editLocale), groupedColumns: ($page.props.columnGroups), groups, isSingleColumn: (($len(($page.props.columnGroups)) != 2)) }" />
    </div>
                    </template>

                </template>
        </template>
    </FormPage>
    <SectionOutlet mount="admin.product.edit.details" :sections="$page.props.sections" />
</template>
