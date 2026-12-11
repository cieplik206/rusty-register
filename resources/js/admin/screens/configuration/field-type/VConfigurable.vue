<!-- `v-configurable`, ported from resources/views/admin/configuration/field-type.html -->
<script>
import { defineComponent } from 'vue'
import { $request, $route } from '@admin/runtime'
import VCountry from './VCountry.vue'
import VState from './VState.vue'

export default defineComponent({
    name: 'VConfigurable',
    components: { VCountry, VState },

    props: [
        'channelCount',
        'currentChannel',
        'currentLocale',
        'dependName',
        'dependValue',
        'fieldData',
        'info',
        'isRequire',
        'label',
        'name',
        'src',
        'validations',
        'value',
        'placeholder',
    ],

    data() {
        return {
            field: JSON.parse(this.fieldData),
        };
    },

    computed: {
        /**
         * The stored comma separated value of a multiselect, as the array it binds to.
         */
        savedSelections() {
            return this.value ? this.value.split(',') : [];
        },

        /**
         * Whether the field holds an uploaded image or file.
         */
        isMediaField() {
            return ['image', 'file'].includes(this.field.type);
        },

        /**
         * The link a stored file is downloaded from, empty while there is nothing stored.
         */
        mediaDownloadUrl() {
            if (
                this.field.type != 'file'
                || ! this.value
            ) {
                return '';
            }

            return `${$route('admin.configuration.download', [$request.route('slug'), $request.route('slug2'), ':path'])}`
                .replace(':path', this.value.split('/')[1]);
        },
    },

    mounted() {
        if (! this.dependName) {
            return;
        }

        const dependElement = document.getElementById(this.dependName);

        if (! dependElement) {
            return;
        }

        dependElement.addEventListener('change', (event) => {
            const value =
                event.target.type === 'checkbox'
                ? (event.target.checked ? '1' : '0')
                : event.target.value;

            this.field['is_visible'] = (this.dependValue ?? '')
                .split(',')
                .map((expected) => ({ true: '1', false: '0' })[expected] ?? expected)
                .includes(value);
        });

        dependElement.dispatchEvent(new Event('change'));
    },
})
</script>

<template>
            <FormField class="last:mb-0!">
                <!-- Title of the input field -->
                <div
                    v-if="field.is_visible"
                    class="flex justify-between"
                >
                    <FormLabel :for="name">
                        {{ label }} <span :class="isRequire"></span>

                        <span
                            v-if="field['channel_based'] && channelCount"
                            class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"
                            v-text="JSON.parse(currentChannel).name"
                        >
                        </span>

                        <span
                            v-if="field['locale_based']"
                            class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"
                            v-text="JSON.parse(currentLocale).name"
                        >
                        </span>
                    </FormLabel>
    </div>

                <!-- Text input -->
                <template v-if="field.type == 'text' && field.is_visible">
                    <FormControl type="text" :id="name" :name="name" :value="value" :rules="validations" :label="label" :placeholder="placeholder" />
    </template>

                <!-- Password input -->
                <template v-if="field.type == 'password' && field.is_visible">
                    <FormControl type="password" :id="name" :name="name" :value="value" :rules="validations" :label="label" :placeholder="placeholder" />
    </template>

                <!-- Number input -->
                <template v-if="field.type == 'number' && field.is_visible">
                    <FormControl type="number" :id="name" :name="name" :rules="validations" :value="value" :label="label" :min="field.name == 'minimum_order_amount'" :placeholder="placeholder" />
    </template>

                <!-- Color Input -->
                <template v-if="field.type == 'color' && field.is_visible">
                    <v-field
                        v-slot="{ field, errors }"
                        :id="name"
                        :name="name"
                        :value="value != '' ? value : '#ffffff'"
                        :label="label"
                        :rules="validations"
                    >
                        <input
                            type="color"
                            v-bind="field"
                            :class="[errors.length ? 'border border-red-500' : '']"
                            class="w-full appearance-none rounded-md border text-sm text-gray-600 transition-all hover:border-gray-400 dark:text-gray-300 dark:hover:border-gray-400"
                        />
                    </v-field>
                </template>

                <!-- Textarea Input -->
                <template v-if="field.type == 'textarea' && field.is_visible">
                    <FormControl type="textarea" class="text-gray-600 dark:text-gray-300" :id="name" :name="name" :rules="validations" :value="value" :label="label" :placeholder="placeholder" />
    </template>

                <!-- Textarea with tinymce -->
                <template v-if="field.type == 'editor' && field.is_visible">
                    <v-field
                        v-slot="{ field, errors }"
                        :name="name"
                    >
                        <textarea
                            :name="name"
                            :id="name.replaceAll('[', '_').replaceAll(']', '_').replaceAll('[]', '_')"
                            :value="value"
                            v-bind="{field, errors}"
                            :class="[errors.length ? 'border border-red-600! hover:border-red-600' : '']"
                            class="w-full rounded-md border px-3 py-2.5 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                        ></textarea>

                        <RichTextEditor :selector="`textarea#${name.replaceAll('[', '_').replaceAll(']', '_').replaceAll('[]', '_')}`" :field="field" />
    </v-field>
                </template>

                <!-- Select input -->
                <template v-if="field.type == 'select' && field.is_visible">
                    <v-field
                        v-slot="data"
                        :id="name"
                        :name="name"
                        :rules="validations"
                        :value="value"
                        :label="label"
                    >
                        <select
                            :id="name"
                            :name="name"
                            v-bind="data.field"
                            :class="[data.errors.length ? 'border border-red-500' : '']"
                            class="custom-select w-full rounded-md border bg-white px-3 py-2.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400"
                        >
                            <option
                                v-for="option in field.options"
                                :value="option.value"
                                v-text="option.title"
                            >
                            </option>
                        </select>
                    </v-field>
                </template>

                <!-- Multiselect Input -->
                <template v-if="field.type == 'multiselect' && field.is_visible">
                    <v-field
                        v-slot="data"
                        :id="name"
                        :name="`${name}[]`"
                        :rules="validations"
                        :value="savedSelections"
                        :label="label"
                    >
                        <select
                            :name="`${name}[]`"
                            v-bind="data.field"
                            v-model="data.value"
                            :class="['custom-select', 'w-full', 'rounded-md', 'border', 'bg-white', 'px-3', 'py-2.5', 'text-sm', 'font-normal', 'text-gray-600', 'transition-all', 'hover:border-gray-400', 'dark:border-gray-800', 'dark:bg-gray-900', 'dark:text-gray-300', 'dark:hover:border-gray-400', data.errors.length && 'border-red-500']"
                            multiple
                        >
                            <option
                                v-for="option in field.options"
                                :key="option.value"
                                :value="option.value"
                            >
                                {{ option.title }}
                            </option>
                        </select>
                    </v-field>
                </template>

                <!-- Boolean/Switch input -->
                <template v-if="field.type == 'boolean' && field.is_visible">
                    <input
                        type="hidden"
                        :name="name"
                        :value="0"
                    />

                    <label class="relative inline-flex cursor-pointer items-center">
                        <input
                            type="checkbox"
                            :name="name"
                            :value="1"
                            :id="name"
                            class="peer sr-only"
                            :checked="[true, 1, '1', 'true'].includes(value)"
                        >

                        <div class="peer h-5 w-9 cursor-pointer rounded-full bg-gray-200 after:absolute after:top-0.5 after:h-4 after:w-4 after:rounded-full after:border after:border-gray-300 after:bg-white after:transition-all after:content-[''] peer-checked:bg-blue-600 peer-checked:after:border-white peer-focus:outline-hidden peer-focus:ring-blue-300 ltr:after:left-0.5 ltr:peer-checked:after:translate-x-full rtl:after:right-0.5 rtl:peer-checked:after:-translate-x-full dark:bg-gray-800 dark:after:border-white dark:after:bg-white dark:peer-checked:bg-blue-600"></div>
                    </label>
                </template>

                <!-- Image And File Input -->
                <template v-if="isMediaField && field.is_visible">
                    <MediaUpload :name="name" :type="field.type" :value="value" :src="src" :download-url="mediaDownloadUrl" :rules="validations" :label="label" />
    </template>

                <template v-if="field.type == 'country' && field.is_visible">
                    <v-country :selected-country="value">
                        <template v-slot:default="{ changeCountry }">
                            <FormField class="flex">
                                <FormControl type="select" :id="name" :name="name" :rules="validations" :value="value" :label="label" @change="changeCountry($event.target.value)">
                                    <option value="">
                                        {{ $t('admin::app.configuration.index.select-country') }}
    </option>

                                    <template v-for="(country, idx1) in $values($core.countries())" :key="idx1">
    <option :value="country?.code">
                                            {{ country?.name }}
                                        </option>
                                    </template>
    </FormControl>
    </FormField>
    </template>
                    </v-country>
                </template>

                <!-- State select Vue component -->
                <template v-if="field.type == 'state' && field.is_visible">
                    <v-state>
                        <template v-slot:default="{ countryStates, country, haveStates, isStateComponenetLoaded }">
                            <div v-if="isStateComponenetLoaded">
                                <template v-if="haveStates()">
                                    <FormField class="flex">
                                        <FormControl type="select" :id="name" :name="name" :rules="validations" :value="value" :label="label">
                                            <option value="">
                                                {{ $t('admin::app.configuration.index.select-state') }}
    </option>

                                            <option value="*">
                                                *
                                            </option>

                                            <option
                                                v-for='(state, index) in countryStates[country]'
                                                :value="state.code"
                                            >
                                                {{ state.default_name }}
                                            </option>
                                        </FormControl>
    </FormField>
    </template>

                                <template v-else>
                                    <FormField class="flex">
                                        <FormControl type="text" :id="name" :name="name" :rules="validations" :value="value" :label="label" />
    </FormField>
    </template>
                            </div>
                        </template>
                    </v-state>
                </template>

                <p
                    v-if="field.info && field.is_visible"
                    class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300"
                    v-text="info"
                >
                </p>

                <!-- validation message -->
                <v-error-message
                    :name="name"
                    v-slot="{ message }"
                >
                    <p
                        class="mt-1 text-xs italic text-red-600"
                        v-text="message"
                    >
                    </p>
                </v-error-message>
            </FormField>    
</template>
