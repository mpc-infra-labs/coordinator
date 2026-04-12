CREATE USER "coordinator" ENCRYPTED PASSWORD '(password)';

-- /* CREATE SCHEMA, TABLES, SEQUENCES */

GRANT CONNECT ON DATABASE "coordinator" TO "coordinator";

GRANT USAGE ON schema "coordination" TO "coordinator";
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA "coordination" TO "coordinator";
