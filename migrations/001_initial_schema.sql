CREATE EXTENSION IF NOT EXISTS "pgcrypto";

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email VARCHAR(255) UNIQUE NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    display_name VARCHAR(255),
    role VARCHAR(50) DEFAULT 'free' NOT NULL,
    jurisdiction VARCHAR(10),
    preferred_language VARCHAR(10) DEFAULT 'en',
    notification_preferences JSONB DEFAULT '{}',
    created_at TIMESTAMPTZ DEFAULT NOW() NOT NULL,
    updated_at TIMESTAMPTZ DEFAULT NOW() NOT NULL
);

CREATE TABLE user_sessions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    refresh_token_hash VARCHAR(255) NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW() NOT NULL
);

CREATE TABLE feature_flags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(100) UNIQUE NOT NULL,
    description TEXT,
    enabled BOOLEAN DEFAULT false NOT NULL,
    required_role VARCHAR(50) DEFAULT 'free' NOT NULL,
    metadata JSONB DEFAULT '{}',
    created_at TIMESTAMPTZ DEFAULT NOW() NOT NULL,
    updated_at TIMESTAMPTZ DEFAULT NOW() NOT NULL
);

CREATE TABLE regulatory_sources (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    country VARCHAR(10) NOT NULL,
    domain VARCHAR(50) NOT NULL,
    name VARCHAR(255) NOT NULL,
    url TEXT NOT NULL,
    poll_interval_seconds INT DEFAULT 86400,
    last_checked_at TIMESTAMPTZ,
    last_content_hash VARCHAR(64),
    status VARCHAR(20) DEFAULT 'active' NOT NULL,
    access_level VARCHAR(10) DEFAULT 'green' NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW() NOT NULL
);

CREATE TABLE regulatory_changes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    source_id UUID REFERENCES regulatory_sources(id),
    title TEXT NOT NULL,
    summary TEXT,
    content_raw TEXT,
    content_processed TEXT,
    domain VARCHAR(50) NOT NULL,
    country VARCHAR(10) NOT NULL,
    effective_date DATE,
    detected_at TIMESTAMPTZ DEFAULT NOW() NOT NULL,
    published_at TIMESTAMPTZ,
    severity VARCHAR(20) DEFAULT 'info' NOT NULL,
    metadata JSONB DEFAULT '{}'
);

CREATE TABLE user_subscriptions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    country VARCHAR(10) NOT NULL,
    domain VARCHAR(50) NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW() NOT NULL,
    UNIQUE(user_id, country, domain)
);

CREATE TABLE notification_log (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    change_id UUID REFERENCES regulatory_changes(id),
    channel VARCHAR(20) NOT NULL,
    status VARCHAR(20) DEFAULT 'pending' NOT NULL,
    sent_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ DEFAULT NOW() NOT NULL
);

CREATE INDEX idx_regulatory_changes_country_domain ON regulatory_changes(country, domain, detected_at DESC);
CREATE INDEX idx_regulatory_changes_source ON regulatory_changes(source_id, detected_at DESC);
CREATE INDEX idx_user_subscriptions_user ON user_subscriptions(user_id);
CREATE INDEX idx_notification_log_user ON notification_log(user_id, created_at DESC);
CREATE INDEX idx_user_sessions_user ON user_sessions(user_id);

INSERT INTO feature_flags (name, description, enabled, required_role) VALUES
    ('advanced_search', 'Advanced search with filters and operators', false, 'premium'),
    ('ai_summaries', 'AI-generated summaries of regulatory changes', false, 'premium'),
    ('email_notifications', 'Email notification delivery', true, 'free'),
    ('multi_jurisdiction', 'Monitor multiple countries simultaneously', false, 'premium'),
    ('api_access', 'REST API access for external integrations', false, 'premium');
