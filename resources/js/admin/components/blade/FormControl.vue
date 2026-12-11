<!--
    `admin::form.control-group.control`: a form control bound to vee-validate, by `type`.

    Attributes go where the Blade component sent them: `name`, `value`, `v-model`, `rules` and
    `label` to `<v-field>`, the rest (`id`, `class`, `placeholder`, listeners...) to the control.
    Its classes come from `ui/variants.ts`.
-->
<script setup lang="ts">
import { computed, inject, useAttrs } from 'vue'
import { FormContextKey, useFieldValue } from 'vee-validate'

import { $core } from '../../runtime'
import VCheckedHandler from '../internal/form/control-group/control/VCheckedHandler.vue'
import VDatePicker from '../internal/flat-picker/date/VDatePicker.vue'
import VDatetimePicker from '../internal/flat-picker/datetime/VDatetimePicker.vue'
import VTimePicker from '../internal/flat-picker/time/VTimePicker.vue'
import { INPUT_CLASS, INPUT_ERROR_CLASS, SELECT_CLASS } from '../ui/variants'
import { except, splitFieldAttrs } from './attrs'
import MediaImages from './MediaImages.vue'
import RichTextEditor from './RichTextEditor.vue'

defineOptions({ inheritAttrs: false })

const props = withDefaults(defineProps<{ type?: string; name?: string }>(), { type: 'text', name: '' })
const attrs = useAttrs() as Record<string, unknown>

const VALUE_KEYS = ['value', 'modelValue', 'onUpdate:modelValue', 'rules', 'label']
const fieldAttrs = computed(() => {
    const keys = ['checkbox', 'radio', 'switch'].includes(props.type)
        ? ['value', 'modelValue', 'onUpdate:modelValue', 'rules', 'label', 'key']
        : ['value', 'modelValue', 'onUpdate:modelValue', 'rules', 'label']
    return splitFieldAttrs(attrs, keys).field
})
const controlAttrs = computed(() => except(attrs, VALUE_KEYS))
const checkAttrs = computed(() => except(attrs, ['rules', 'label', 'key']))
const labelAttrs = computed(() => except(attrs, [...VALUE_KEYS, 'key', 'id', 'name']))

/** A `checked` attribute (static, or bound to true) checks the control once vee-validate has it. */
const initiallyChecked = computed(() =>
    attrs.checked === true || attrs.checked === '' || attrs.checked === 'checked' ? '1' : '',
)
const tinymce = computed(() => attrs.tinymce !== undefined && attrs.tinymce !== false && attrs.tinymce !== 'false')
const currencySymbol = computed(() => $core.currencySymbol($core.getBaseCurrencyCode()))

/**
 * Screens read a control through its ref as they read the element in Blade
 * (`$refs.importType.value`): the field's current value, reactive.
 */
const current = inject(FormContextKey, null) ? useFieldValue(() => props.name) : computed(() => undefined)
defineExpose({
    get value() {
        return current.value
    },
})
</script>

<template>
    <v-field
        v-if="['hidden', 'text', 'email', 'password', 'number'].includes(type)"
        v-slot="{ field, errors }"
        v-bind="fieldAttrs"
        :name="name"
    >
        <input
            :type="type"
            :name="name"
            v-bind="{ ...field, ...controlAttrs }"
            :class="[INPUT_CLASS, errors.length ? INPUT_ERROR_CLASS : '']"
        />
    </v-field>

    <v-field v-else-if="type === 'price'" v-slot="{ field, errors }" v-bind="fieldAttrs" :name="name">
        <div
            class="flex w-full items-center overflow-hidden rounded-md border text-sm text-gray-600 transition-all focus-within:border-gray-400 hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
            :class="[errors.length ? INPUT_ERROR_CLASS : '']"
        >
            <span class="py-2.5 text-gray-500 ltr:pl-4 rtl:pr-4">
                <slot name="currency">{{ currencySymbol }}</slot>
            </span>
            <input
                type="text"
                :name="name"
                v-bind="{ ...field, ...controlAttrs }"
                class="w-full p-2.5 text-sm text-gray-600 dark:bg-gray-900 dark:text-gray-300"
            />
        </div>
    </v-field>

    <v-field
        v-else-if="type === 'file'"
        v-slot="{ field, errors, handleChange, handleBlur }"
        v-bind="fieldAttrs"
        :name="name"
    >
        <input
            type="file"
            v-bind="{ name: field.name, ...controlAttrs }"
            :class="[
                'w-full rounded-md border px-3 py-2.5 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:file:bg-gray-800 dark:file:dark:text-white dark:hover:border-gray-400 dark:focus:border-gray-400',
                errors.length ? INPUT_ERROR_CLASS : '',
            ]"
            @change="handleChange"
            @blur="handleBlur"
        />
    </v-field>

    <v-field v-else-if="type === 'color'" v-slot="{ field, errors }" v-bind="except(attrs, ['class'])" :name="name">
        <input
            type="color"
            v-bind="{ ...field, ...except(attrs, ['value']) }"
            :class="[
                'w-full appearance-none rounded-md border text-sm text-gray-600 transition-all hover:border-gray-400 dark:text-gray-300 dark:hover:border-gray-400',
                errors.length ? 'border border-red-500' : '',
            ]"
        />
    </v-field>

    <v-field v-else-if="type === 'textarea'" v-slot="{ field, errors }" v-bind="fieldAttrs" :name="name">
        <textarea
            :name="name"
            v-bind="{ ...field, ...controlAttrs }"
            :class="[INPUT_CLASS, errors.length ? INPUT_ERROR_CLASS : '']"
        ></textarea>

        <RichTextEditor
            v-if="tinymce"
            :selector="'textarea#' + (attrs.id as string)"
            :prompt="(attrs.prompt as string) ?? ''"
            :field="field"
        />
    </v-field>

    <v-field v-else-if="type === 'date' || type === 'datetime'" v-slot="{ field, errors }" v-bind="fieldAttrs" :name="name">
        <component :is="type === 'date' ? VDatePicker : VDatetimePicker" v-bind="type === 'date' ? controlAttrs : {}">
            <input
                :name="name"
                v-bind="{ ...field, ...controlAttrs }"
                :class="[INPUT_CLASS, errors.length ? INPUT_ERROR_CLASS : '']"
                autocomplete="off"
            />
        </component>
    </v-field>

    <v-field v-else-if="type === 'time'" v-slot="{ field, errors }" v-bind="fieldAttrs" :name="name">
        <VTimePicker>
            <input
                type="time"
                :name="name"
                v-bind="{ ...field, ...controlAttrs }"
                :class="[
                    'flex w-full min-h-9.75 rounded-md border px-3 py-2.5 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400',
                    errors.length ? INPUT_ERROR_CLASS : '',
                ]"
                autocomplete="off"
            />
        </VTimePicker>
    </v-field>

    <v-field v-else-if="type === 'select'" v-slot="{ field, errors }" v-bind="fieldAttrs" :name="name">
        <select
            :name="name"
            v-bind="{ ...field, ...controlAttrs }"
            :class="[SELECT_CLASS, errors.length ? 'border border-red-500' : '']"
        >
            <slot />
        </select>
    </v-field>

    <v-field
        v-else-if="type === 'multiselect'"
        as="select"
        v-bind="attrs"
        :class="[
            'flex w-full flex-col rounded-md border bg-white px-3 py-2.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400',
        ]"
        :name="name"
        multiple
    >
        <slot />
    </v-field>

    <template v-else-if="type === 'checkbox'">
        <v-field v-slot="{ field }" type="checkbox" class="hidden" v-bind="fieldAttrs" :name="name">
            <input type="checkbox" :name="name" v-bind="{ ...field, ...checkAttrs }" class="peer sr-only" />
            <VCheckedHandler :field="field" :checked="initiallyChecked" />
        </v-field>
        <label
            v-bind="labelAttrs"
            :for="attrs.id as string | undefined"
            :class="[
                'icon-uncheckbox peer-checked:icon-checked text-2xl peer-checked:text-blue-600',
                attrs.disabled ? 'cursor-not-allowed opacity-70' : 'cursor-pointer',
            ]"
        ></label>
    </template>

    <template v-else-if="type === 'radio'">
        <v-field v-slot="{ field }" type="radio" class="hidden" v-bind="fieldAttrs" :name="name">
            <input type="radio" :name="name" v-bind="{ ...field, ...checkAttrs }" class="peer sr-only" />
            <VCheckedHandler class="hidden" :field="field" :checked="initiallyChecked" />
        </v-field>
        <label
            class="icon-radio-normal peer-checked:icon-radio-selected cursor-pointer text-2xl peer-checked:text-blue-600"
            v-bind="labelAttrs"
            :for="attrs.id as string | undefined"
        ></label>
    </template>

    <label v-else-if="type === 'switch'" class="relative inline-flex cursor-pointer items-center">
        <v-field v-slot="{ field }" type="checkbox" class="hidden" v-bind="fieldAttrs" :name="name">
            <input
                type="checkbox"
                :name="name"
                :id="name"
                class="peer sr-only"
                v-bind="{ ...field, ...except(attrs, ['modelValue', 'onUpdate:modelValue', 'rules', 'label', 'key']) }"
            />
            <VCheckedHandler class="hidden" :field="field" :checked="initiallyChecked" />
        </v-field>
        <label
            class="peer h-5 w-9 cursor-pointer rounded-full bg-gray-200 after:absolute after:top-0.5 after:h-4 after:w-4 after:rounded-full after:border after:border-gray-300 after:bg-white after:transition-all after:content-[''] peer-checked:bg-blue-600 peer-checked:after:border-white peer-focus:outline-hidden peer-focus:ring-blue-300 peer-focus-visible:ring-2 dark:bg-gray-800 dark:after:border-white dark:after:bg-white dark:peer-checked:bg-blue-600 ltr:after:left-0.5 ltr:peer-checked:after:translate-x-full rtl:after:right-0.5 rtl:peer-checked:after:-translate-x-full"
            :for="name"
        ></label>
    </label>

    <MediaImages v-else-if="type === 'image'" :name="name" v-bind="attrs" />

    <v-field v-else-if="type === 'custom'" v-slot="slotProps" v-bind="attrs" :name="name">
        <slot v-bind="slotProps" />
    </v-field>
</template>
