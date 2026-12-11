<!-- Ported from resources/views/admin/catalog/products/edit/controls.html -->
<script setup lang="ts">
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'
import { useFormErrors, useSetFormValues } from 'vee-validate'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))

const errors = useFormErrors()
const setValues = useSetFormValues()
</script>

<template>
        <template v-if="partialScope.attribute?.type == 'text'">
    <v-field
                type="text"
                :name="partialScope.attribute?.code"
                :rules="$rules(partialScope.attribute?.validations)"
                :value="($truthy($old(partialScope.attribute?.code)) ? $old(partialScope.attribute?.code) : partialScope.product?.[partialScope.attribute?.code])"
                v-slot="{ field }"
                :label="partialScope.attribute?.admin_name"
            >
                <input
                    type="text"
                    :id="partialScope.attribute?.code"
                    :class="[errors[`${partialScope.attribute?.code}`] ? 'border border-red-600 hover:border-red-600' : '']"
                    class="w-full rounded-md border px-3 py-2.5 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                    :name="partialScope.attribute?.code"
                    v-bind="field"
                    v-slugify="partialScope.attribute?.code == 'url_key'"
                    v-slugify-target="partialScope.attribute?.code == 'name' ? { target: 'url_key', set: setValues } : null"
                >
            </v-field>

                </template><template v-else-if="partialScope.attribute?.type == 'price'">
    <FormControl type="price" :id="partialScope.attribute?.code" :class="(partialScope.attribute?.code == 'price' ? 'py-2.5 bg-gray-50 text-xl font-bold' : '')" :name="partialScope.attribute?.code" :rules="$rules(partialScope.attribute?.validations)" :value="($truthy($old(partialScope.attribute?.code)) ? $old(partialScope.attribute?.code) : partialScope.product?.[partialScope.attribute?.code])" :label="partialScope.attribute?.admin_name" :slot-attrs="{ 'currency': { 'class': $cat('dark:text-gray-300 ', (partialScope.attribute?.code == 'price' ? 'bg-gray-50 dark:bg-gray-900 text-xl' : '')) } }"><template #currency>
                    {{ $core.currencySymbol($core.getBaseCurrencyCode()) }}
                </template>

            </FormControl>
                </template><template v-else-if="partialScope.attribute?.type == 'textarea'">
    <FormControl type="textarea" :id="partialScope.attribute?.code" :name="partialScope.attribute?.code" :rules="$rules(partialScope.attribute?.validations)" :value="($truthy($old(partialScope.attribute?.code)) ? $old(partialScope.attribute?.code) : partialScope.product?.[partialScope.attribute?.code])" :label="partialScope.attribute?.admin_name" :tinymce="$truthy(partialScope.attribute?.enable_wysiwyg)" />
                </template><template v-else-if="partialScope.attribute?.type == 'date'">
    <FormControl type="date" :id="partialScope.attribute?.code" :name="partialScope.attribute?.code" :rules="$rules(partialScope.attribute?.validations)" :value="($truthy($old(partialScope.attribute?.code)) ? $old(partialScope.attribute?.code) : partialScope.product?.[partialScope.attribute?.code])" :label="partialScope.attribute?.admin_name" />
                </template><template v-else-if="partialScope.attribute?.type == 'datetime'">
    <FormControl type="datetime" :name="partialScope.attribute?.code" :rules="$rules(partialScope.attribute?.validations)" :value="($truthy($old(partialScope.attribute?.code)) ? $old(partialScope.attribute?.code) : partialScope.product?.[partialScope.attribute?.code])" :label="partialScope.attribute?.admin_name" />
                </template><template v-else-if="partialScope.attribute?.type == 'select'">
            <AdvanceSelect :name="partialScope.attribute?.code" :options="(partialScope.attribute?.select_options)" :value="$str((($truthy($old(partialScope.attribute?.code)) ? $old(partialScope.attribute?.code) : partialScope.product?.[partialScope.attribute?.code])))" :placeholder="partialScope.attribute?.admin_name" :label="partialScope.attribute?.admin_name" :clearable="(($truthy(partialScope.attribute?.is_required) ? 'false' : 'true'))" :rules="$rules(partialScope.attribute?.validations)" />
                </template><template v-else-if="partialScope.attribute?.type == 'multiselect'">
            <AdvanceMultiselect :name="$cat(partialScope.attribute?.code, '[]')" :options="(partialScope.attribute?.select_options)" :value="$list((($truthy($old(partialScope.attribute?.code)) ? $old(partialScope.attribute?.code) : $list($reject($split($str($or(partialScope.product?.[partialScope.attribute?.code], '')), ','), 'equalto', '')))))" :placeholder="partialScope.attribute?.admin_name" :label="partialScope.attribute?.admin_name" :rules="$rules(partialScope.attribute?.validations)" />
                </template><template v-else-if="partialScope.attribute?.type == 'checkbox'">
            <template v-for="(option, idx1) in $values(partialScope.attribute?.options)" :key="idx1">
    <div class="mb-2 flex items-center gap-2.5 last:mb-0!">
                    <FormControl type="checkbox" :id="$cat(partialScope.attribute?.code, '_', option?.id)" :name="$cat(partialScope.attribute?.code, '[]')" :rules="$rules(partialScope.attribute?.validations)" :value="option?.id" :for="$cat(partialScope.attribute?.code, '_', option?.id)" :label="partialScope.attribute?.admin_name" :checked="$in(option?.id, (($truthy($old(partialScope.attribute?.code)) ? $old(partialScope.attribute?.code) : $split(partialScope.product?.[partialScope.attribute?.code], ','))))" />
                    <label
                        class="cursor-pointer select-none text-xs font-medium text-gray-600 dark:text-gray-300"
                        :for="$cat(partialScope.attribute?.code, '_', option?.id)"

                    >
                        {{ option?.admin_name }}
                    </label>
                </div>
            </template>
                </template><template v-else-if="partialScope.attribute?.type == 'boolean'">
            <FormControl type="switch" :id="partialScope.attribute?.code" :name="partialScope.attribute?.code" :value="1" :label="partialScope.attribute?.admin_name" :checked="$truthy((($truthy($old(partialScope.attribute?.code)) ? $old(partialScope.attribute?.code) : partialScope.product?.[partialScope.attribute?.code])))" />
                </template><template v-else-if="$in(partialScope.attribute?.type, ['image', 'file'])">
            <MediaUpload :name="partialScope.attribute?.code" :type="partialScope.attribute?.type" :value="(partialScope.product?.[partialScope.attribute?.code])" :src="(partialScope.attribute?.media_source)" :download-url="(($truthy((partialScope.product?.[partialScope.attribute?.code])) ? $route('admin.catalog.products.file.download', [partialScope.product?.id, partialScope.attribute?.id]) : ''))" :rules="$rules((($truthy((partialScope.product?.[partialScope.attribute?.code])) ? partialScope.attribute?.validations_without_required : partialScope.attribute?.validations)))" :extensions="(partialScope.attribute?.type == 'image' ? 'bmp, jpeg, jpg, png, webp' : '')" :label="partialScope.attribute?.admin_name" :removable="($truthy(partialScope.attribute?.is_required) ? '0' : '1')" />
            </template>
</template>
